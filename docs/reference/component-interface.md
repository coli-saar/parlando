# Component interface

A Parlando game is a WebAssembly component that exports the world `game` of the interface `parlando:game@5.0.0`. The [Python](python-game-sdk.md) and [Rust](rust-game-sdk.md) SDKs implement this interface; this page specifies it for those who implement it in another language or inspect a component directly. [Write a game in another language](../guides/build/write-a-game-in-another-language.md) describes the procedure.

The component has no access to the file system, the network, the clock, the environment, or credentials. Its only possible import is the logging interface, which a component declares only if it writes to the session log. Each session gets a separate instance of the component. The instance owns the game state; the host owns connections, scheduling, and the research record. `parlando check --package ZIP` verifies a built package with the host's own loader.

## The interface

The WIT definition, from [`rust-server/wit/game.wit`](../../rust-server/wit/game.wit):

```wit
// One isolated component instance owns one game's mutable session state.
package parlando:game@5.0.0;

interface mechanics {
    enum role { a, b }

    // The producer's codec guarantees that each payload follows its declared
    // compact MessagePack schema. The host may forward it without parsing.
    // Checkpoints contain all data needed to resume the game in a fresh instance,
    // including its random state.
    // Omit the checkpoint to recover by replaying deterministic actions.
    record frame {
        checkpoint: option<list<u8>>,
        view-a: list<u8>,
        view-b: list<u8>,
        completion: option<list<u8>>,
        metadata: option<list<u8>>,
    }

    // One accepted action: the resulting frame and what each role perceives of it.
    // The host never shows the action itself to either role. The actor is always
    // notified; the other role only when it has an observation or its view changed.
    record transition {
        frame: frame,
        observation-a: option<list<u8>>,
        observation-b: option<list<u8>>,
    }

    // Describe configuration, actions, and the other payloads as a JSON game schema.
    // The host calls this on a separate instance before creating sessions.
    describe: func() -> string;

    // Initialize from one schema-encoded configuration value and the recorded seed.
    init: func(config: list<u8>, seed: u64) -> result<frame, string>;
    // Recover in a fresh instance. An error means this checkpoint is incompatible.
    restore: func(checkpoint: list<u8>) -> result<_, string>;
    // Attempt one schema-encoded action. A rejection must leave session state unchanged.
    step: func(actor: role, action: list<u8>) -> result<transition, string>;
}

// The one capability the host lends to a game. It is imported only by components
// that call it, so games built before it existed still load unchanged.
interface logging {
    // Append one arbitrary UTF-8 text to the session's research log, attributed to the
    // game. The host queues it without blocking and never traps because of it. An error
    // means the session's log has already closed; entries have no size or count limit.
    // Entries written while the host rebuilds a lost instance by replaying accepted
    // actions are discarded, so each log call is recorded once per accepted execution.
    log: func(text: string) -> result<_, string>;
}

world game {
    import logging;
    export mechanics;
}
```

## Sessions, frames, and transitions

The guest receives one MessagePack configuration and a recorded seed in
`init`, which returns a frame. Each `step` receives the acting role and one
MessagePack action. It returns either a rule-rejection code or a transition:
the resulting frame plus an optional observation for each role. A rejection
leaves the entire session state, including the random generator, unchanged.
Each frame carries two complete role views, optional completion and
transition metadata, and an optional opaque recovery checkpoint.

A view describes the current state and an observation describes one
transition. The host never shows the submitted action to either player. After
an accepted move, the actor always receives a notice with its optional
observation and new view. The other role receives one only when the game gave
it an observation or its view changed; otherwise it receives nothing. Use
observations for what a player notices happen, such as "your partner added two
ticks", and leave them empty for private actions. Reconnecting restores only
the current view, so anything a player must still see after a reload belongs in
its view. The research corpus records every action, each role's observation,
and which roles were notified, together with transition metadata.

In the Rust SDK, declare `type ObservationA` and `type ObservationB` (use `()`
when a role never observes anything) and return
`Observed::none().with_b(observation)` or similar from `step`. In Python,
return `Observed(a=..., b=...)`. A scenario step can assert the notices with
`notices: { a: …, b: … }`, where `null` means the role is sent nothing, `{}` a
notice without observation, and `{ observation: … }` a notice with one.

## Writing to the session log

A game can record diagnostic text in the session's research log while it runs.
Call `parlando_game_sdk::log(text)` in Rust or `parlando_game_sdk.log(text)` in
Python from any `Game` method: `init`, `step`, `restore`, the view methods or
`completion`. The text is arbitrary UTF-8 with no required structure; a game
that wants structure encodes it, for example as JSON. The host stores each
accepted entry as a `log` event with `source: "game"` and no participant, so
exports and the dashboard show it beside the entries that agents and browser
clients write.

```rust
use parlando_game_sdk::log;

// Inside Game::step: record a decision that no view or observation shows.
let _ = log(format!("dealt {card} to {}", actor.as_str()));
```

A log call is fire and forget. The host queues the entry without blocking and
never traps the game because of it. Rust's `log` returns `Result<(), LogError>`
and Python's returns `False` only when the session's log has already closed; most
games ignore the result. Entries have no size or count limit, and the host
persists every entry in order.

Logging is a side effect outside the deterministic game state, so it follows
the recovery rules. When the host loses a game instance, for example after a
rejected action rolls back or the guest traps, it rebuilds the instance by
replaying the accepted actions and discards log calls made during that replay.
A replayed turn therefore does not log a second time. A rejected action keeps
any entries it logged before it was rejected. In ordinary native unit tests
`log` discards the text.

A component that imports the logging interface loads only on a host that
supports it (Parlando 0.8.0 or later). A Rust component imports it only if its
code calls `log`, so Rust games that never log load on every host that supports
their world. componentize-py imports every function of the world, so every
Python component built with this SDK version needs a 0.8.0 or later host,
whether or not the game calls `log`.

## The declaration

Implement `describe() -> string` on the component. The returned UTF-8 JSON
document describes eight payloads: the configuration, the action, each role's
view, each role's transition observation, the completion value, and the
transition metadata. The host calls
`describe` once on a disposable instance while loading the component. It
validates the declaration before accepting sessions. The declaration applies
to all configurations, seeds and sessions of that build. The component digest
identifies the matching declaration for replay.

A Rust game can derive `GameValue` alongside Serde. This generates both
the declaration and the writer from the same Rust type. For example, the
following helpers declare a score view for both roles and an action with a
string tag in its public representation.

```rust
use parlando_game_sdk::{
    encode_compact, ComponentValue, GameValue, GameSchema, Schema,
};
use serde::{Deserialize, Serialize};

#[derive(GameValue, Deserialize, Serialize)]
struct View {
    score: u32,
}

#[derive(GameValue, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Action {
    Play { card: String },
    Pass,
}

// Return this string from the guest's describe export.
fn description() -> Result<String, String> {
    GameSchema::new(
        Schema::Dynamic, Action::schema(), View::schema(), View::schema(),
        Schema::Null, Schema::Null, Schema::U64, Schema::Dynamic,
    ).to_description()
}

// Put the returned bytes in the appropriate role's frame field.
fn score_view(score: u32) -> Result<Vec<u8>, String> {
    encode_compact(&View { score })
}

// A local agent can read by public field name.
fn read_score(view: &ComponentValue) -> anyhow::Result<u32> {
    Ok(view.decode::<View>()?.score)
}
```

In this example a score of seven travels as the two bytes `91 07`, a
MessagePack array containing the integer. A browser, remote agent, or
persisted record sees `{"score":7}`. A local policy can deserialize a subset
of the named fields and borrow text from the host's buffer. To send an action,
construct a `ComponentValue::from_typed(&action)`. The host puts the fields
in the declared order. For a Rust action with `GameValue`, the guest calls
`parlando_game_sdk::decode_declared::<Action>(&bytes)`. Its generated
reader constructs the action directly from field slots and the numeric variant
tag. Derive it on the action and its nested declared Rust types. Fields can
borrow strings for the lifetime of the input. Use `decode_with_schema` when
the type needs its Serde deserializer or the declaration is available only
at runtime.
A local policy that shares the game's action type can instead pass
`encode_compact(&action)` bytes and `factory.schema().action.clone()` to
`ComponentValue::from_schema_bytes`. The host can borrow those bytes
directly when submitting the action. The gRPC protocol expects objects at
the top level of actions and views.

## The compact encoding

Each descriptor contains a `type` and, for compound types, a `value`.
Here is a complete declaration for a game taking a Boolean action, returning
a one-field score view for each seat, no transition observations, and an
unsigned terminal result.

```json
{
  "config": {"type":"dynamic"},
  "action": {"type":"bool"},
  "view_a": {"type":"struct","value":[{"name":"score","schema":{"type":"u64"}}]},
  "view_b": {"type":"struct","value":[{"name":"score","schema":{"type":"u64"}}]},
  "observation_a": {"type":"null"},
  "observation_b": {"type":"null"},
  "completion": {"type":"u64"},
  "metadata": {"type":"dynamic"}
}
```

| Descriptor type | Compact MessagePack representation |
|---|---|
| `null`, `bool`, `i64`, `u64`, `f64`, `string` | Corresponding scalar. Strings contain UTF-8 and floats must be finite. |
| `dynamic` | One ordinary JSON-shaped MessagePack value, including string keys for objects. |
| `option`, `list`, `map` | The `value` descriptor specifies the child type. An option uses nil or the child value. A list uses an array. A map retains its UTF-8 keys. |
| `tuple` | An array with the exact length and order of the child descriptors in `value`. |
| `struct` | An array with one slot per declared field in order. An absent optional value occupies a nil slot. A field declared with `"omit_none":true` is omitted in the public object when its value is nil. |
| `enum` | A zero-based variant number when every variant is a unit variant. Otherwise an array starting with that number, followed by every payload field in order. |

An enum declaration specifies its named representation and its variants. For
the Rust action above the enum's `value` is the following object.

```json
{
  "representation": {"type":"internal","value":{"tag":"type"}},
  "variants": [
    {"name":"play","payload":{"type":"struct","value":[{"name":"card","schema":{"type":"string"}}]}},
    {"name":"pass","payload":{"type":"unit"}}
  ]
}
```

The public action `{"type":"play","card":"ace"}` travels as `[0,"ace"]`.
The host uses the declaration to recover the names. External tagging and
adjacent tagging are also supported. Declarations must give fields and
variants unique public names. Choose explicit tagged variants for your game.
Use `dynamic` for data whose structure is determined at runtime.

Payloads have no size limit, but may nest at most 64 containers. Supply each
required field in named input, including fields with a Rust construction
default. A compatible producer enforces these rules while
writing. The host can retain or forward the bytes until a consumer reads them. Opaque recovery checkpoints use the
game's own encoding. They have no associated view schema.

## Resource limits and recovery

Parlando serves the role views from the selected frame. A component has no
separate operation to list available actions. A policy can use affordances
included in its own view. Keep role-private information out of the other role's
view and out of shared metadata. The guest has no filesystem, network, clock,
environment, or credential imports. Treat the game configuration as guest input
and keep provider credentials in host-side secret settings. By default the host gives
each guest call 50 million Wasmtime fuel units. Guest memory, tables and
core Wasm instances have no host-imposed cap. A guest trap, including fuel exhaustion, is an execution failure.

Use `parlando serve --wasm-metering none` to remove the per-call fuel budget
for every game on the server. An unmetered
game can loop indefinitely inside a call. For headless evaluations, select the
mode with `execution.wasm_metering` in the [run file](agent-run-files.md#execution).

The host stores a full checkpoint only when the guest returns one. A checkpoint
contains all guest state needed to restore that position in a fresh instance,
including the random number generator. Recovery and historical replay use
recorded checkpoints where available and re-execute actions for positions
without one. A game that relies on nondeterminism must return a checkpoint from
`init` and from every accepted `step` so the recorded result can be recovered.
Historical replay requires the same component bytes recorded at session
creation. Retain deployed component binaries for sessions you plan to replay
after an upgrade.


## Conformance tests

Install the Rust `wasm32-unknown-unknown` target and make `wasm-tools` available
on your PATH. Run the suite from the repository root.

```sh
rustup target add wasm32-unknown-unknown
make test-components
```

The suite builds a Rust guest with fault injection and an independent guest
written in WebAssembly text format. It checks that the host uses the WIT
interface, isolates sessions, preserves committed views after a guest failure,
restores checkpoints, and matches the native fixture in a headless experiment.
The generated test components are written to `target/component-tests/`.
