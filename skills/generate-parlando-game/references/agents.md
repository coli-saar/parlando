# Agent integration

An agent controls one seat and receives the same role-private view, seat
observations and shared completion as a participant. Use the observations, the
views and the other player's messages as policy inputs. An agent never sees an
action, neither its own nor the partner's. It is notified after each of its own
accepted actions, and after a partner action only when the game gave it an
observation or its view changed. Anything an agent needs to infer from the
partner's move must therefore come from its observation or view. Keep private policy state per session and
use the recorded seed for reproducible choices. The game validates every
proposed action.

## Write a typed Rust policy

Use the same `parlando-game-sdk` dependency as the game. Share the game's
Rust action, view and completion definitions, with `GameValue` derived for
the compact payloads when both are in one crate. For an independent policy
crate, build the game ZIP and use `parlando agent new <agent-id> --game "$PACKAGE"`
to generate Rust types from the game's schema, including Python games. Import `Role` and the derive from
`parlando_game_sdk`, and import the policy API from
`parlando_game_sdk::agent`.

Implement `Agent` with `#[parlando_game_sdk::agent::async_trait]` and
declare `Config`, `Action`, `View`, `Observation` and `Completion`. `Observation` is the game's observation type for this seat (`()` when the game gives it none). Declare the policy ID,
name, implementation version and configuration fields in `definition`.
The ID and name must match the agent package manifest. The implementation
version identifies the policy. The manifest version identifies the archive
release.

- Construct one fresh policy in `init(InitContext)` using the typed settings,
  assigned role and recorded seed. Use `start` to receive the initial view.
- `observe` receives a `Delivery<Self::Observation, Self::View>`. Handle the
  optional transition before the optional partner message. A transition
  carries this seat's optional observation and resulting view, with no actor
  or action. Use `LazyView<T>` only when the policy can ignore complete
  views on some transitions, and call `decode()` on the branches that use them.
- Implement `respond(RespondReason)` using `Response::action`,
  `Response::message`, `Response::action_and_message` or
  `Response::default()` to yield. When a response includes a move and text,
  the runtime sends the message only after it accepts the move. The live
  runtime can deliver chat text or finalized speech transcripts and can
  schedule a wakeup requested with `wake_after`. For headless experiments,
  let the experiment schedule supply decisions and return no wakeup request.
- Use `finish` for terminal completion and `shutdown` to release resources.

In the policy's Rust `cdylib` crate, invoke
`parlando_game_sdk::agent::export_agent!(Policy)` at crate root. When the
policy and mechanics share a crate, use a project feature to select one export
per build. A separate agent crate needs no SDK feature. The import-free WASM
callback must complete in one poll. Use the remote gRPC option for network
inference or other work that needs an asynchronous service.

## Build and exercise separate archives

Create `agent.yaml` next to the project. Use the target game's ID and the
policy's own stable ID, display name and semantic archive version:

```yaml
game: last-screening
id: last_screening.operator
name: Screening partner
version: 1.0.0
cargo_manifest: server/Cargo.toml
features: [agent-component]
```

The example uses a feature because the game and policy share this crate.
Omit `features` for an independent policy crate without a feature gate. For
an existing WASM component, use `component: path/to/agent.wasm` instead of
the Cargo fields. Paths resolve relative to the manifest.

Run native policy tests and build the independent agent ZIP. Build the game
first and use `set-game` to record its archive version and checksum in the
agent manifest. The project defines which features its native tests need.

```sh
cargo test --manifest-path server/Cargo.toml --features agent-component --lib
parlando build
parlando agent set-game dist/last-screening-0.1.0.zip --manifest agent.yaml
parlando build --manifest agent.yaml
parlando check --package dist/agent-last_screening.operator-1.0.0.zip
```

The build checks the policy's compact payload layouts against the pinned game.
The archive check validates the agent component interface and its declared
identity. Exercise behavior by configuring both seats with
the intended factory IDs and running a seeded headless experiment:

```sh
parlando run experiment.yaml --package dist/last-screening-0.1.0.zip \
  --agent dist/agent-last_screening.operator-1.0.0.zip
```

Check completed sessions, the notices each seat received, accepted and rejected actions, message order and
terminal outcomes. Use a full trace when verifying parity across native and
WASM execution. For a live pilot, test the relevant role, dialogue and
presentation timing in the browser. Upload the game ZIP first and the agent
ZIP separately, then choose the installed factory in the game dashboard's
experiment configuration.
See [deployment](config-deployment.md) for the package and authority workflow.

## Use a remote gRPC service

For a policy running in an independent process, select `remote_grpc` and
configure its endpoint and settings in the experiment. The Python service can
use the public `parlando_agent_sdk` package. It receives transitions and
partner messages through `observe_transition(observation, view)`, where
`observation` is `None` when the game gave this seat none, and
`observe_message`. The remote service speaks `parlando.agent.v6`.
Use `Response.action_with_message` for a move with text, and return `None`
to yield. Keep model-provider credentials in the agent process. Follow the
[remote-agent guide](https://coli-saar.github.io/parlando/guides/agents/write-an-agent/#remote-agents-in-python)
for endpoint authentication and service setup.

For the Beacon starter, use `beacon.tick_on_request`. Pilot one turn without a request, then say “charge the beacon” in a speech experiment or send it in typed chat. Verify that one request produces one legal tick.
