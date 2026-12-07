# Rust game SDK

The crate `parlando-game-sdk` is used to write a game's rules in Rust, and to write local agents. [Write the game rules](../guides/build/write-the-game-rules.md) and [Write an agent](../guides/agents/write-an-agent.md) introduce the concepts; this page lists the API of version 0.8.0. A project created with `parlando new --lang rust` or `parlando agent new` already depends on the crate:

```toml
[dependencies]
parlando-game-sdk = "=0.8.0"
serde = { version = "1", features = ["derive"] }
```

## Games

```rust
use parlando_game_sdk::{export, log, Game, GameValue, Observed, Rejection, Role};
```

### `Game`

```rust
pub trait Game: Sized + 'static {
    type Config;            // decoded configuration
    type Action;            // decoded action
    type ViewA<'a>;         // role A's view; may borrow from the state
    type ViewB<'a>;
    type ObservationA;      // use () for "never"
    type ObservationB;
    type Completion<'a>;
    type Metadata<'a>;

    fn init(config: Self::Config, seed: u64) -> Result<Self, String>;
    fn step(&mut self, actor: Role, action: Self::Action)
        -> Result<Observed<Self::ObservationA, Self::ObservationB>, Rejection>;
    fn view_a(&self) -> Self::ViewA<'_>;
    fn view_b(&self) -> Self::ViewB<'_>;
    fn completion(&self) -> Option<Self::Completion<'_>> { None }
    fn metadata(&self) -> Option<Self::Metadata<'_>> { None }
    fn checkpoint(&self) -> Option<Vec<u8>> { None }
    fn restore(checkpoint: &[u8]) -> Result<Self, String>;   // default: unsupported
}
```

The operations have the same meaning as in the [Python SDK](python-game-sdk.md#game). `init` returns `Err` for an invalid configuration. `step` must return `Err(Rejection)` before it changes the state. Without `checkpoint`, the host restores a session by replaying its actions from the seed.

### `Observed`

```rust
Observed::none()
Observed::none().with_a(observation_a)
Observed::none().with_a(a).with_b(b)
```

### `Rejection` and `Role`

`Rejection::new("code")` creates a refusal with a stable code. `Role::A` and `Role::B`; `role.as_str()` returns `"A"` or `"B"`.

### `export!`

```rust
export!(Pantry);
```

Exports the game as a component. Call it once at the crate root of a `cdylib` crate.

### `log`

```rust
let _ = log(format!("dealt {card} to {}", actor.as_str()));
```

Writes text to the session's research log from any `Game` method. The entry is exported as a `log` event with source `game`. It returns `Err(LogError)` only when the session's log has already closed; games normally ignore the result. When the host rebuilds a session by replaying its actions, it discards the log calls made during the replay, so each turn is logged once. In native tests, `log` discards the text. A component imports the logging interface only if it calls `log`, and such a component requires a host running Parlando 0.8.0 or later.

### Declaring types

All declared types implement `GameValue`, which provides their schema and compact encoding. Derive it together with Serde:

```rust
#[derive(Serialize, Deserialize, GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Action {
    Place { item: String, slot: u8 },
    Clear { slot: u8 },
    Finish,
}
```

The derive honors the Serde attributes `rename`, `rename_all`, `tag`, and `content`. `GameValue` is implemented for `()`, `bool`, the signed and unsigned integer types, `f32`, `f64`, `char`, `str`, `String`, `Cow<str>`, `Option<T>`, `Vec<T>`, slices, arrays, maps with `String` keys, references, and `serde_json::Value` (an undeclared dynamic value).

## Local agents

```rust
use parlando_game_sdk::agent::{
    async_trait, export_agent, Agent, Definition, Delivery, InitContext, RespondReason, Response, Result,
};
```

A local agent is compiled to WebAssembly and runs inside the host. It has no access to the network, the file system, or the clock, and each callback must complete without waiting. An agent that needs external resources, such as a language model, is written as a [remote agent](python-agent-sdk.md).

### `Agent`

```rust
#[async_trait]
pub trait Agent: Send + Sized + 'static {
    type Config: DeserializeOwned + Send;   // the agent's settings
    type Action;                            // the game's action type
    type View;                              // the view of the agent's role
    type Observation;                       // the observation of the agent's role
    type Completion;

    fn definition() -> Definition;
    async fn init(context: InitContext<Self::Config>) -> Result<Self>;
    async fn start(&mut self, view: Self::View) -> Result<()> { Ok(()) }
    async fn observe(&mut self, event: Delivery<Self::Observation, Self::View>) -> Result<()> { Ok(()) }
    async fn respond(&mut self, reason: RespondReason) -> Result<Response<Self::Action>>;
    async fn finish(&mut self, completion: Self::Completion) -> Result<()> { Ok(()) }
    async fn shutdown(&mut self) -> Result<()> { Ok(()) }
}
```

The types are generated from the game's declarations into `src/game.rs` (`game::Action`, `game::ViewA`, `game::ViewB`, `game::ObservationA`, `game::ObservationB`, `game::Completion`). `parlando agent set-game` regenerates them.

| Item | Fields or values |
| --- | --- |
| `InitContext<C>` | `config: C`, `role: Role`, `seed: u64` |
| `Delivery<O, V>` | `transition: Option<Transition<O, V>>`, `message: Option<Message>`; if both are present, the transition came first |
| `Transition<O, V>` | `observation: Option<O>` (`None` if the game reported none), `view: V`, `own_action: bool` |
| `Message` | `sender: Role`, `text: String` |
| `RespondReason` | `SessionStarted`, `AfterObservation`, `Scheduled`, `WakeupDue`, `ActionRejected(code)` |
| `Response<A>` | `action: Option<A>`, `message: Option<String>`, `wakeup: Option<WakeupRequest>` |
| `WakeupRequest` | `After(Duration)`, `Cancel` |

`Response` has the constructors `Response::action(a)`, `Response::message(text)`, `Response::action_and_message(a, text)` (the message is sent only if the action is accepted), and `Response::default()` (do nothing). `.wake_after(duration)` adds a wakeup request, which replaces any pending one.

### `Definition`

```rust
Definition {
    id: "pantry.literal_builder",
    name: "Literal Builder",
    version: env!("CARGO_PKG_VERSION"),
    description: "Follows explicit instructions and asks when an item is unclear.",
    config_fields: "[]",
}
```

`id`, `name`, and `version` identify the agent in the dashboard and in the export. `config_fields` is a JSON array that declares the agent's settings; the dashboard renders a form from it. Each field has `key`, `label`, `help`, `required`, `default_value`, and a `type`: `json`, `string` (with optional `format`: `plain`, `uri`, or `yaml`), `boolean`, `integer` or `number` (with optional `minimum` and `maximum`), `choice` (with `choices`, a list of `value` and `label`), `object` (with nested `fields`), or `secret_reference`.

### `export_agent!`

```rust
export_agent!(Policy);
```

Exports the agent as a component. Call it once at the crate root.
