# Remote agent protocol

A remote agent is a gRPC server that implements the service `parlando.agent.v6.AgentService`. Parlando's `remote_grpc` factory is the client. The [Python agent SDK](python-agent-sdk.md) implements the server side; this page specifies the protocol for those who implement an agent in another language. The definitions are in [`rust-server/proto/`](../../rust-server/proto/).

## Calls

For each session and role that a remote agent plays, Parlando

1. calls `CreateAgent` with the role (`"A"` or `"B"`), the seed, the agent's settings (the **Remote configuration** YAML as a JSON object), and, in training runs, a checkpoint ID. The server returns an `agent_id`, which identifies the agent in all further calls;
2. calls `Start` with the agent's first view;
3. calls `Observe` for every delivery: a transition the role perceived, a message from the partner, or both, and `Respond` whenever the agent may act;
4. calls `Finish` with the completion record if the game ended;
5. calls `Shutdown`.

Calls for the same `agent_id` never overlap. Calls have no time limit and carry no gRPC deadline.

Views, observations, actions, and completions are JSON values in the game's public form, transported as `google.protobuf.Struct` or `Value`. Actions and views must be JSON objects at the top level.

## Responses

`RespondResponse.response` is absent when the agent declines to act. Otherwise `AgentResponse` contains an optional `action`, an optional `message`, and an optional `wakeup`: `after` a duration, replacing any pending wakeup, or `cancel`. An action with a message sends the message only if the action is accepted.

Every response may carry `session_logs`, a list of text entries that Parlando adds to the session log and exports as `log` events with source `agent`.

`RespondRequest.available_actions_provided` and `available_actions` are kept for compatibility with earlier versions; Parlando does not provide action lists, and the field is `false`.

## Transport and authentication

Parlando connects without TLS only to loopback addresses. Any other endpoint must use `https`, its host name must be listed in `PARLANDO_REMOTE_AGENT_ALLOWED_HOSTS` on the Parlando host, and Parlando sends `authorization: Bearer TOKEN` with the value of `PARLANDO_REMOTE_AGENT_TOKEN`. The agent server must reject calls without the correct token. The Python SDK limits gRPC messages to 1 MiB in each direction.

## Service definition

```protobuf
syntax = "proto3";

// The Rust remote-agent adapter and the Python SDK use this interface for one
// agent instance per assigned seat. CreateAgent returns the ID for subsequent
// callbacks. Respond distinguishes an omitted action list from an empty one,
// and an absent response lets the agent yield. Replies carry session log entries
// back to the caller that owns the session.
package parlando.agent.v6;

import "google/protobuf/struct.proto";
import "google/protobuf/duration.proto";

service AgentService {
  rpc CreateAgent(CreateAgentRequest) returns (CreateAgentResponse);
  rpc Start(StartRequest) returns (ObserveResponse);
  rpc Observe(ObserveRequest) returns (ObserveResponse);
  rpc Finish(FinishRequest) returns (ObserveResponse);
  rpc Respond(RespondRequest) returns (RespondResponse);
  rpc Shutdown(ShutdownRequest) returns (ShutdownResponse);
}

message CreateAgentRequest {
  string role = 1;
  uint64 seed = 2;
  google.protobuf.Struct config = 3;
  // Opaque learner checkpoint selected by the experiment runner, if any.
  optional string checkpoint_id = 4;
}

message CreateAgentResponse {
  string agent_id = 1;
  repeated string session_logs = 2;
}

// Delivers the agent's first complete role-private view.
message StartRequest {
  string agent_id = 1;
  google.protobuf.Struct view = 2;
}

message FinishRequest {
  string agent_id = 1;
  google.protobuf.Struct completion = 2;
}

// One role-safe delivery. A perceived transition and accompanying chat share one
// request. Submitted actions are never delivered: an agent learns about a transition
// only through the game's observation for its role and its resulting view. The agent is
// always notified of its own accepted actions; of partner actions only when the game
// gave it an observation or its view changed.
message ObserveRequest {
  string agent_id = 1;
  message Transition {
    // Absent when the game reported no observation; a JSON null is a unit observation.
    google.protobuf.Value observation = 1;
    google.protobuf.Struct view = 2;
    // True when this transition accepts the agent's own action.
    bool own_action = 3;
  }

  message Message {
    string sender = 1;
    string text = 2;
  }

  Transition transition = 2;
  Message message = 3;
}

message ObserveResponse {
  repeated string session_logs = 1;
}

message DecisionReason {
  enum Kind {
    UNSPECIFIED = 0;
    SESSION_STARTED = 1;
    AFTER_OBSERVATION = 2;
    SCHEDULED = 3;
    WAKEUP_DUE = 4;
    ACTION_REJECTED = 5;
  }
  Kind kind = 1;
  string rejection_code = 2;
}

message WakeupRequest {
  oneof request {
    google.protobuf.Duration after = 1;
    bool cancel = 2;
  }
}

message RespondRequest {
  string agent_id = 1;
  bool available_actions_provided = 2;
  repeated google.protobuf.Struct available_actions = 3;
  DecisionReason reason = 4;
}

message AgentResponse {
  optional string message = 1;
  optional google.protobuf.Struct action = 2;
  WakeupRequest wakeup = 3;
}

message RespondResponse {
  optional AgentResponse response = 1;
  repeated string session_logs = 2;
}

message ShutdownRequest {
  string agent_id = 1;
}

message ShutdownResponse {
  repeated string session_logs = 1;
}
```

## Learner service

A remote learner for reinforcement learning implements `parlando.rl.v1.LearnerService`, usually on the same server as the agent service. Parlando calls `Train` with a batch of trajectory steps and a base checkpoint and expects the ID of the new checkpoint. A repeated call with the same `update_id` must return the same checkpoint. See [Train an agent with reinforcement learning](../guides/agents/train-with-reinforcement-learning.md).

```protobuf
syntax = "proto3";

// The experiment runner groups role-specific trajectory steps into updates.
// A learner receives the update ID and base checkpoint and returns the resulting
// checkpoint ID. A retry of the same update must refer to the same result.
package parlando.rl.v1;

import "google/protobuf/struct.proto";

// Applies idempotent training updates to learner-owned checkpoints.
service LearnerService {
  rpc Train(TrainRequest) returns (TrainResponse);
}

// Applies one runner-defined update batch to an immutable base checkpoint.
message TrainRequest {
  string update_id = 1;
  string base_checkpoint_id = 2;
  uint64 completed_epochs = 3;
  repeated TrajectoryStep steps = 4;
  google.protobuf.Struct settings = 5;
}

// Returns the new immutable checkpoint and optional scalar training diagnostics.
message TrainResponse {
  string checkpoint_id = 1;
  map<string, double> metrics = 2;
}

// Represents one role-safe action transition from the named learner.
message TrajectoryStep {
  string run_id = 1;
  string plan_id = 2;
  uint64 decision = 3;
  string scenario = 4;
  string role = 5;
  string agent = 6;
  string checkpoint_id = 7;
  string reward = 8;
  string reward_version = 9;
  google.protobuf.Value observation = 10;
  google.protobuf.Value available_actions = 11;
  google.protobuf.Value action = 12;
  bool accepted = 13;
  google.protobuf.Struct rejection = 14;
  RoleRewards rewards = 15;
  google.protobuf.Value next_observation = 16;
  bool terminal = 17;
}

// Preserves the two fixed game-role rewards without assuming zero-sum play.
message RoleRewards {
  double player_a = 1;
  double player_b = 2;
}
```
