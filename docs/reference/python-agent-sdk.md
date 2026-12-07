# Python agent SDK

The package `parlando-remote-agent` (import name `parlando_agent_sdk`) implements a remote agent: a gRPC server that Parlando calls through the `remote_grpc` factory. [Write an agent](../guides/agents/write-an-agent.md) introduces the concepts; this page lists the API of version 0.8.0. Requires Python 3.10 or later.

```python
from parlando_agent_sdk import (
    Agent, Context, Decision, Delivery, Message, NO_OBSERVATION, Reason, Transition,
    WakeupRequest, Learner, serve, add_agent_service, add_learner_service,
)
```

## Serving

```python
serve(factory, host="127.0.0.1", port=50051,
      certificate_chain=None, private_key=None, client_ca=None, max_agents=128)
```

Runs a gRPC server until it is interrupted. Parlando creates one agent per session and role through `factory`, which is either an `Agent` subclass, called without arguments, or a function that receives a `Context` and returns an `Agent` (or an awaitable of one). At most `max_agents` agents exist at the same time.

On a loopback address (`127.0.0.1`, `::1`, `localhost`), the server runs without TLS. On any other address, it requires `certificate_chain` and `private_key`, and in addition either `client_ca` (mutual TLS) or a bearer token in the environment variable `PARLANDO_REMOTE_AGENT_TOKEN`. The host must then be configured with the same token and must allow the agent's host name; see [Pair participants with an agent](../guides/run/pair-participants-with-an-agent.md).

`add_agent_service(server, factory, max_agents=128)` and `add_learner_service(server, learner)` register the services on a `grpc.aio.Server` that the caller creates and runs. This is how one process serves an agent and a learner on the same port.

## `Context`

| Field | Meaning |
| --- | --- |
| `role` | `"A"` or `"B"` |
| `seed` | The agent's seed, from the experiment's **Random seed** or drawn by the host |
| `settings` | The **Remote configuration** YAML, parsed into a dictionary |
| `checkpoint_id` | The checkpoint to play with, in reinforcement-learning runs; otherwise `None` |
| `logger` | A `SessionLogger`. `context.logger.log(text)` writes an entry to the session log, which is exported as a `log` event with source `agent`. |

## `Agent`

Subclass `Agent` and override the callbacks you need. All callbacks are `async`. Parlando calls them in the order `start`, then any number of `observe` and `decide`, then `finish` if the game ended, then `shutdown`. Calls for the same agent never overlap.

| Callback | Meaning |
| --- | --- |
| `start(view)` | The agent's first view |
| `observe(delivery)` | A transition the role perceived, a message from the partner, or both |
| `decide(reason) -> Decision` | An opportunity to act |
| `finish(completion)` | The game's completion record |
| `shutdown()` | Release resources |

The default `observe` calls `observe_transition(observation, view)` and `observe_message(sender, text)`, which can be overridden instead.

### Deliveries

| Type | Fields |
| --- | --- |
| `Delivery` | `transition: Transition \| None`, `message: Message \| None`; if both are present, the transition came first |
| `Transition` | `observation`, `view`, `own_action` |
| `Message` | `sender` (`"A"` or `"B"`), `text` |

`observation` is `NO_OBSERVATION` if the game reported none (test with `is NO_OBSERVATION`), `None` if the game's observation is the unit value, and otherwise the observation as a JSON value. The action itself is never delivered, not even the agent's own; `own_action` is `True` for the transition that accepted the agent's own action.

### Decisions

`Reason.kind` is one of

| Kind | When |
| --- | --- |
| `session_started` | after `start` |
| `after_observation` | after one or more deliveries |
| `action_rejected` | after the agent's action was rejected; `Reason.rejection_code` holds the game's code |
| `wakeup_due` | a requested wakeup is due |
| `scheduled` | the schedule of an agent–agent run selected this agent |

`Decision(action=None, message=None, wakeup=None)` may contain an action (a dictionary in the game's JSON form), a message, both, or neither. `wakeup` is `WakeupRequest.after(timedelta)`, which replaces the pending wakeup, or `WakeupRequest.cancel()`. An agent has at most one pending wakeup. Wakeups are not available in agent–agent runs.

When the agent reaches the **Invalid-action limit** of rejected actions or a callback fails, Parlando stops calling it for the rest of the session. [Control when an agent acts](../guides/agents/control-when-an-agent-acts.md) describes the timing in detail.

### Older interface

`respond(available_actions) -> Response | None`, with `Response.action(...)`, `Response.message(...)`, and `Response.action_with_message(...)`, is the interface of earlier versions. The default `decide` calls it. New agents should implement `decide`.

## `Learner`

```python
class MyLearner(Learner):
    async def train(self, update_id, base_checkpoint_id, completed_epochs, steps, settings) -> str:
        ...
```

Trains on one batch of trajectory steps and returns the identifier of the new checkpoint. `train` must be idempotent: called again with the same `update_id`, it must return the same checkpoint. Raise `ValueError` to reject a batch. See [Train an agent with reinforcement learning](../guides/agents/train-with-reinforcement-learning.md).
