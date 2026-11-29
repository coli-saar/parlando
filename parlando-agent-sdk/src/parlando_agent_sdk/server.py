"""Async gRPC server wrapper for Parlando remote agents.

The Rust remote-agent adapter calls this service with protobuf requests. Each created Python
agent has its own callback lock and session logger. Observations, decisions, and shutdown
acquire that lock, and successful callback responses carry the drained log entries. A
yielded decision and a missing list of available actions retain their distinct wire
meanings. Accepted actions are never delivered to agents; a transition carries the game's
observation for the role (`NO_OBSERVATION` when absent, `None` for JSON null) and the
resulting view. The learner service passes update identity, base checkpoint, and trajectory data
to Learner.train and returns its checkpoint ID.
"""

from __future__ import annotations

import asyncio
import hmac
import inspect
import os
import threading
import uuid
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager
from dataclasses import dataclass, field
from datetime import timedelta
from typing import Any, Awaitable, Callable, Literal, Optional

import grpc
from google.protobuf import json_format
from google.protobuf.struct_pb2 import Struct, Value

from .generated import (
    parlando_agent_v6_pb2,
    parlando_agent_v6_pb2_grpc,
    parlando_rl_v1_pb2,
    parlando_rl_v1_pb2_grpc,
)


def _generated_modules() -> tuple[Any, Any]:
    """Returns the package-relative generated agent protocol modules."""
    return parlando_agent_v6_pb2, parlando_agent_v6_pb2_grpc


def _learner_modules() -> tuple[Any, Any]:
    """Returns the package-relative generated learner protocol modules."""
    return parlando_rl_v1_pb2, parlando_rl_v1_pb2_grpc


PlayerRole = Literal["A", "B"]


class SessionLogger:
    """Buffers arbitrary text for delivery to the owning Parlando session."""

    _MAX_ENTRY_BYTES = 64 * 1024
    _MAX_SESSION_BYTES = 8 * 1024 * 1024

    def __init__(self) -> None:
        """Creates one thread-safe session-local buffer."""
        self._entries: list[str] = []
        self._accepted_bytes = 0
        self._lock = threading.Lock()

    def log(self, message: str) -> None:
        """Accepts arbitrary text subject to the protocol's bounded byte limits."""
        if not isinstance(message, str):
            raise TypeError("session log messages must be strings")
        size = len(message.encode("utf-8"))
        if size > self._MAX_ENTRY_BYTES:
            raise ValueError("session log entry exceeds the byte limit")
        with self._lock:
            if self._accepted_bytes + size > self._MAX_SESSION_BYTES:
                raise ValueError("session log byte limit is exhausted")
            self._accepted_bytes += size
            self._entries.append(message)

    def _drain(self) -> list[str]:
        """Removes entries for one response while retaining the session byte total."""
        with self._lock:
            entries = self._entries
            self._entries = []
            return entries


@dataclass(frozen=True)
class Context:
    """Session-local information supplied before an agent receives game data."""

    role: PlayerRole
    seed: int
    settings: dict[str, Any]
    checkpoint_id: str | None = None
    logger: SessionLogger = field(default_factory=SessionLogger)


class _NoObservation:
    """Type of the NO_OBSERVATION sentinel."""

    _instance: "_NoObservation | None" = None

    def __new__(cls) -> "_NoObservation":
        """Returns the unique sentinel instance."""
        if cls._instance is None:
            cls._instance = super().__new__(cls)
        return cls._instance

    def __repr__(self) -> str:
        """Names the sentinel in logs and test failures."""
        return "NO_OBSERVATION"

    def __bool__(self) -> bool:
        """Makes the sentinel falsy, like an absent value."""
        return False


NO_OBSERVATION = _NoObservation()
"""Marks a transition for which the game reported no observation.

It is distinct from `None`: a game whose observation is the unit value delivers JSON null,
which arrives as `None`. Test with `observation is NO_OBSERVATION`.
"""


@dataclass(frozen=True)
class Transition:
    """One perceived transition: the game's observation for this role and the resulting view.

    Accepted actions are never delivered, so a transition has neither actor nor action. The
    observation is `NO_OBSERVATION` when the game reported none for this role (the agent was
    notified because it acted itself or because its view changed). It is `None` when the game
    reported the unit observation (JSON null), and otherwise the decoded JSON value.
    """

    observation: Any
    view: dict[str, Any]
    own_action: bool = False
    """True when this transition accepts the agent's own action, false for a perceived
    partner action."""


@dataclass(frozen=True)
class Message:
    """Player-to-player chat delivered to its recipient."""

    sender: PlayerRole
    text: str


@dataclass(frozen=True)
class Delivery:
    """One committed delivery containing a perceived transition, chat, or both."""

    transition: Transition | None = None
    message: Message | None = None


@dataclass(frozen=True)
class Reason:
    """The host event that triggered a decision, with a game code on rejection."""

    kind: Literal[
        "session_started", "after_observation", "scheduled", "wakeup_due", "action_rejected"
    ]
    rejection_code: str | None = None


@dataclass(frozen=True)
class WakeupRequest:
    """Replaces the live one-shot timer after a delay, or cancels it."""

    delay: timedelta | None = None

    def __post_init__(self) -> None:
        """Checks that a requested delay is representable by protobuf Duration."""
        if self.delay is not None and not timedelta() <= self.delay <= timedelta(days=3_652_500):
            raise ValueError("wake-up delay is outside the protobuf Duration range")

    @classmethod
    def after(cls, delay: timedelta) -> "WakeupRequest":
        """Replaces any pending timer with one due after the given delay."""
        return cls(delay)

    @classmethod
    def cancel(cls) -> "WakeupRequest":
        """Removes any pending timer."""
        return cls()


@dataclass(frozen=True)
class Decision:
    """Optional action, player message, and live wakeup update from one decision."""

    action: dict[str, Any] | None = None
    message: str | None = None
    wakeup: WakeupRequest | None = None


@dataclass(frozen=True)
class Response:
    """Non-empty response returned by a Python agent decision call."""

    _action: Optional[dict[str, Any]] = None
    _message: Optional[str] = None

    def __post_init__(self) -> None:
        """Rejects the empty value because declining to respond is represented by None."""
        if self._action is None and self._message is None:
            raise ValueError("Response must include an action or message")

    @staticmethod
    def action(action: dict[str, Any]) -> "Response":
        """Creates an action-only agent response."""
        return Response(_action=action)

    @staticmethod
    def message(message: str) -> "Response":
        """Creates a message-only agent response."""
        return Response(_message=message)

    @staticmethod
    def action_with_message(action: dict[str, Any], message: str) -> "Response":
        """Creates a combined action and message agent response."""
        return Response(_action=action, _message=message)


class Agent:
    """Base class for Python remote agents."""

    async def start(self, view: dict[str, Any]) -> None:
        """Receives the first complete role-private view after initialization."""
        return None

    async def observe(self, delivery: Delivery) -> None:
        """Receives one role-specific delivery, including both facets of a combined response.

        Override this instead of `observe_transition` to read `Transition.own_action`.
        """
        if delivery.transition is not None:
            transition = delivery.transition
            await self.observe_transition(transition.observation, transition.view)
        if delivery.message is not None:
            message = delivery.message
            await self.observe_message(message.sender, message.text)

    async def decide(self, reason: Reason) -> Decision:
        """Returns the agent's response to the given decision opportunity."""
        response = await self.respond(None)
        if response is None:
            return Decision()
        return Decision(action=response._action, message=response._message)

    async def observe_transition(self, observation: Any, view: dict[str, Any]) -> None:
        """Observes one perceived transition and the resulting role-private view.

        Accepted actions are never delivered; the agent learns of a transition only through
        the game's observation for its role and its resulting view. `observation` is
        `NO_OBSERVATION` when the game reported none, `None` for the unit observation (JSON
        null), and otherwise the decoded JSON value. Compare with `is NO_OBSERVATION`.
        """
        return None

    async def observe_message(self, sender: PlayerRole, text: str) -> None:
        """Observes a player-to-player message from a known role."""
        return None

    async def finish(self, completion: dict[str, Any]) -> None:
        """Receives the shared game-specific terminal result before shutdown."""
        return None

    async def respond(
        self, available_actions: Optional[list[dict[str, Any]]]
    ) -> Optional[Response]:
        """Optionally acts from the latest observation. Component hosts pass None.

        Older protocol callers may still supply an action catalogue.
        """
        return None

    async def shutdown(self) -> None:
        """Releases any per-agent resources before shutdown."""
        return None


AgentFactory = Callable[[Context], Agent | Awaitable[Agent]]


@dataclass
class _AgentInstance:
    """Binds one agent to its callback order and session log for its entire lifetime."""

    agent: Agent
    logger: SessionLogger
    lock: asyncio.Lock = field(default_factory=asyncio.Lock)


class _AgentService:
    """Generated gRPC servicer implementation backed by Python Agent instances."""

    def __init__(
        self, factory: AgentFactory, auth_token: str | None = None, max_agents: int = 128
    ) -> None:
        """Creates a service that instantiates one Python agent per CreateAgent call."""
        self._factory = factory
        self._auth_token = auth_token
        self._max_agents = max_agents
        self._agents: dict[str, _AgentInstance] = {}
        self._creating_agents = 0
        self._pb2, _pb2_grpc = _generated_modules()

    async def _authenticate(self, context: grpc.aio.ServicerContext) -> None:
        """Rejects an RPC whose bearer metadata does not match the runtime-only token."""
        if self._auth_token is None:
            return
        supplied = dict(context.invocation_metadata()).get("authorization", "")
        expected = f"Bearer {self._auth_token}"
        if not hmac.compare_digest(supplied, expected):
            await context.abort(grpc.StatusCode.UNAUTHENTICATED, "authentication required")

    async def CreateAgent(self, request: Any, context: grpc.aio.ServicerContext) -> Any:
        """Handles a remote CreateAgent request from the Rust server."""
        await self._authenticate(context)
        if request.role not in {"A", "B"}:
            await context.abort(grpc.StatusCode.INVALID_ARGUMENT, "unknown player role")
        # All registry operations run on the gRPC event loop. Reserve capacity before
        # awaiting the factory so concurrently starting instances count toward the limit.
        if len(self._agents) + self._creating_agents >= self._max_agents:
            await context.abort(grpc.StatusCode.RESOURCE_EXHAUSTED, "agent capacity reached")
        self._creating_agents += 1
        try:
            logger = SessionLogger()
            init_context = Context(
                role=request.role,
                seed=request.seed,
                settings=_struct_to_dict(request.config),
                checkpoint_id=_optional_checkpoint(request),
                logger=logger,
            )
            maybe_agent = self._factory(init_context)
            agent = (
                await maybe_agent if inspect.isawaitable(maybe_agent) else maybe_agent
            )
            agent_id = str(uuid.uuid4())
            self._agents[agent_id] = _AgentInstance(agent, logger)
        finally:
            self._creating_agents -= 1
        return self._pb2.CreateAgentResponse(
            agent_id=agent_id, session_logs=logger._drain()
        )

    @asynccontextmanager
    async def _instance(
        self, agent_id: str, context: grpc.aio.ServicerContext
    ) -> AsyncIterator[_AgentInstance]:
        """Serializes a callback with other callbacks and shutdown for this instance."""
        await self._authenticate(context)
        instance = self._agents.get(agent_id)
        if instance is None:
            await context.abort(grpc.StatusCode.NOT_FOUND, "unknown agent_id")
        async with instance.lock:
            if agent_id not in self._agents:
                await context.abort(grpc.StatusCode.NOT_FOUND, "unknown agent_id")
            yield instance

    async def Start(self, request: Any, context: grpc.aio.ServicerContext) -> Any:
        """Handles a remote Start request from the Rust server."""
        async with self._instance(request.agent_id, context) as instance:
            await instance.agent.start(_struct_to_dict(request.view))
            return self._pb2.ObserveResponse(session_logs=instance.logger._drain())

    async def Observe(self, request: Any, context: grpc.aio.ServicerContext) -> Any:
        """Delivers a combined observation under the instance's callback lock."""
        async with self._instance(request.agent_id, context) as instance:
            transition = None
            message = None
            if request.HasField("transition"):
                incoming = request.transition
                transition = Transition(
                    _value_to_python(incoming.observation)
                    if incoming.HasField("observation")
                    else NO_OBSERVATION,
                    _struct_to_dict(incoming.view),
                    incoming.own_action,
                )
            if request.HasField("message"):
                message = Message(request.message.sender, request.message.text)
            await instance.agent.observe(Delivery(transition, message))
            return self._pb2.ObserveResponse(session_logs=instance.logger._drain())

    async def Finish(self, request: Any, context: grpc.aio.ServicerContext) -> Any:
        """Handles a remote Finish request from the Rust server."""
        async with self._instance(request.agent_id, context) as instance:
            await instance.agent.finish(_struct_to_dict(request.completion))
            return self._pb2.ObserveResponse(session_logs=instance.logger._drain())

    async def Respond(self, request: Any, context: grpc.aio.ServicerContext) -> Any:
        """Handles a remote Respond request from the Rust server."""
        async with self._instance(request.agent_id, context) as instance:
            if request.HasField("reason"):
                try:
                    kind = request.reason.Kind.Name(request.reason.kind).lower()
                except ValueError:
                    await context.abort(grpc.StatusCode.INVALID_ARGUMENT, "unknown decision reason")
                if kind == "unspecified":
                    await context.abort(grpc.StatusCode.INVALID_ARGUMENT, "missing decision reason")
                decision = await instance.agent.decide(
                    Reason(kind, request.reason.rejection_code if kind == "action_rejected" else None)
                )
                return self._pb2.RespondResponse(
                    response=_decision_to_proto(self._pb2, decision),
                    session_logs=instance.logger._drain(),
                )
            result = await instance.agent.respond(_available_actions(request))
            logs = instance.logger._drain()
            if result is None:
                return self._pb2.RespondResponse(session_logs=logs)
            return self._pb2.RespondResponse(
                response=_response_to_proto(self._pb2, result), session_logs=logs
            )

    async def Shutdown(self, request: Any, context: grpc.aio.ServicerContext) -> Any:
        """Handles a remote Shutdown request from the Rust server."""
        await self._authenticate(context)
        instance = self._agents.get(request.agent_id)
        if instance is None:
            return self._pb2.ShutdownResponse(session_logs=[])
        async with instance.lock:
            if request.agent_id not in self._agents:
                return self._pb2.ShutdownResponse(session_logs=[])
            try:
                await instance.agent.shutdown()
                return self._pb2.ShutdownResponse(session_logs=instance.logger._drain())
            finally:
                del self._agents[request.agent_id]


async def _serve_async(
    factory: type[Agent] | AgentFactory,
    host: str = "127.0.0.1",
    port: int = 50051,
    certificate_chain: bytes | None = None,
    private_key: bytes | None = None,
    client_ca: bytes | None = None,
    max_agents: int = 128,
) -> None:
    """Starts a bounded gRPC server, requiring TLS for every non-loopback binding."""
    if max_agents <= 0:
        raise ValueError("max_agents must be greater than zero")
    if not 0 <= port <= 65535:
        raise ValueError("port must be between 0 and 65535")
    auth_token = os.environ.get("PARLANDO_REMOTE_AGENT_TOKEN") or None
    server = grpc.aio.server(
        options=(
            ("grpc.max_receive_message_length", 1_048_576),
            ("grpc.max_send_message_length", 1_048_576),
            ("grpc.max_concurrent_streams", 128),
        )
    )
    add_agent_service(server, factory, max_agents=max_agents)
    if (certificate_chain is None) != (private_key is None):
        raise ValueError("certificate_chain and private_key must be configured together")
    if certificate_chain is not None and private_key is not None:
        credentials = grpc.ssl_server_credentials(
            ((private_key, certificate_chain),),
            root_certificates=client_ca,
            require_client_auth=client_ca is not None,
        )
        server.add_secure_port(f"{host}:{port}", credentials)
    elif host in {"127.0.0.1", "::1", "localhost"}:
        server.add_insecure_port(f"{host}:{port}")
    else:
        raise ValueError("non-loopback remote-agent bindings require TLS credentials")
    if host not in {"127.0.0.1", "::1", "localhost"} and client_ca is None and auth_token is None:
        raise ValueError("non-loopback remote-agent bindings require mTLS or a bearer token")
    await server.start()
    try:
        await server.wait_for_termination()
    finally:
        # Stop inside the live event loop so Ctrl-C does not leave gRPC cleanup pending.
        await server.stop(grace=1.0)


def add_agent_service(
    server: grpc.aio.Server,
    factory: type[Agent] | AgentFactory,
    *,
    max_agents: int = 128,
) -> None:
    """Registers Parlando's agent service on an existing asynchronous gRPC server.

    This is useful when one process must expose an ordinary Parlando agent and a
    related control service, such as an RL learner, on the same loopback port.
    The caller owns server binding, startup, and shutdown. Transport authentication
    is read from `PARLANDO_REMOTE_AGENT_TOKEN`.
    """
    if max_agents <= 0:
        raise ValueError("max_agents must be greater than zero")
    _pb2, pb2_grpc = _generated_modules()

    def normalized_factory(context: Context) -> Agent | Awaitable[Agent]:
        """Creates an Agent from either a zero-argument class or a context-aware factory."""
        if isinstance(factory, type):
            return factory()
        return factory(context)

    pb2_grpc.add_AgentServiceServicer_to_server(
        _AgentService(
            normalized_factory,
            os.environ.get("PARLANDO_REMOTE_AGENT_TOKEN") or None,
            max_agents,
        ),
        server,
    )


class Learner:
    """Base class for a remote checkpoint-producing learner."""

    async def train(
        self,
        update_id: str,
        base_checkpoint_id: str,
        completed_epochs: int,
        steps: list[dict[str, Any]],
        settings: dict[str, Any],
    ) -> str:
        """Applies one idempotent batch and returns an immutable checkpoint ID."""
        raise NotImplementedError


def add_learner_service(server: grpc.aio.Server, learner: Learner) -> None:
    """Registers the game-independent Parlando learner service."""
    pb2, pb2_grpc = _learner_modules()

    class Service(pb2_grpc.LearnerServiceServicer):
        """Translates protobuf envelopes into ordinary Python values."""

        async def Train(self, request: Any, context: grpc.aio.ServicerContext) -> Any:
            """Delegates one training batch and maps validation errors to gRPC status."""
            try:
                steps = [
                    json_format.MessageToDict(step, preserving_proto_field_name=True)
                    for step in request.steps
                ]
                checkpoint = await learner.train(
                    request.update_id,
                    request.base_checkpoint_id,
                    request.completed_epochs,
                    steps,
                    _struct_to_dict(request.settings),
                )
                return pb2.TrainResponse(checkpoint_id=checkpoint)
            except ValueError as exc:
                await context.abort(grpc.StatusCode.INVALID_ARGUMENT, str(exc))

    pb2_grpc.add_LearnerServiceServicer_to_server(Service(), server)


def serve(
    factory: type[Agent] | AgentFactory,
    host: str = "127.0.0.1",
    port: int = 50051,
    certificate_chain: bytes | None = None,
    private_key: bytes | None = None,
    client_ca: bytes | None = None,
    max_agents: int = 128,
) -> None:
    """Runs a Python Parlando agent server with the selected TLS or loopback policy."""
    asyncio.run(
        _serve_async(
            factory,
            host=host,
            port=port,
            certificate_chain=certificate_chain,
            private_key=private_key,
            client_ca=client_ca,
            max_agents=max_agents,
        )
    )


def _struct_to_dict(value: Struct) -> dict[str, Any]:
    """Converts a protobuf Struct into a plain Python dictionary."""
    return json_format.MessageToDict(value, preserving_proto_field_name=True)


def _value_to_python(value: Value) -> Any:
    """Converts a protobuf Value into its JSON-compatible Python value; null becomes None."""
    return json_format.MessageToDict(value, preserving_proto_field_name=True)


def _optional_checkpoint(request: Any) -> str | None:
    """Reads checkpoint presence using the generated protobuf presence contract."""
    return str(request.checkpoint_id) if request.HasField("checkpoint_id") else None


def _dict_to_struct(value: dict[str, Any]) -> Struct:
    """Converts a plain Python dictionary into a protobuf Struct."""
    struct = Struct()
    json_format.ParseDict(value, struct)
    return struct


def _available_actions(request: Any) -> Optional[list[dict[str, Any]]]:
    """Converts optional protobuf action hints into plain Python dictionaries."""
    if not request.available_actions_provided:
        return None
    return [_struct_to_dict(action) for action in request.available_actions]


def _response_to_proto(pb2: Any, response: Response) -> Any:
    """Converts a Response into the generated protobuf response type."""
    converted = pb2.AgentResponse()
    if response._message is not None:
        converted.message = response._message
    if response._action is not None:
        converted.action.CopyFrom(_dict_to_struct(response._action))
    return converted


def _decision_to_proto(pb2: Any, decision: Decision) -> Any:
    """Serializes the three independent fields of the agent's decision."""
    converted = pb2.AgentResponse()
    if decision.action is not None:
        converted.action.CopyFrom(_dict_to_struct(decision.action))
    if decision.message is not None:
        converted.message = decision.message
    if decision.wakeup is not None:
        delay = decision.wakeup.delay
        if delay is None:
            converted.wakeup.cancel = True
        else:
            converted.wakeup.after.FromTimedelta(delay)
    return converted
