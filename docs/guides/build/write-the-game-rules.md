# Write the game rules

The rules of a Parlando game are a small program that holds the state of one session, decides whether actions are legal, and computes what each role sees. This guide describes how the rules are structured, how the Python and Rust SDKs express that structure, and the constraints the rules must respect so that sessions can be recorded and replayed faithfully. [Chapter 2 of the tutorial](../../tutorial/2-write-the-rules.md) develops a complete Python example step by step. This guide uses the same game, Pantry, and shows it in both languages.

## The eight declarations

Every game declares eight types. Parlando derives the wire format, the schema it validates against, and the JSON representation that the browser and agents see from these declarations.

| Declaration | Purpose | Seen by |
| --- | --- | --- |
| Configuration | Settings an experimenter enters for the game | The rules, once per session |
| Action | What a player can submit | The rules |
| View A, View B | What each role may know about the current state | Role A, role B |
| Observation A, Observation B | What each role notices about one accepted action | Role A, role B |
| Completion | The shared result when the game ends | Both roles, and the research record |
| Metadata | Information about one accepted action for the research record | The research record only |

A type that a game never produces is declared as `None` in Python and `()` in Rust.

The declarations can use booleans, signed and unsigned integers, floating-point numbers, strings, lists, string-keyed maps, optional values, nested records, and tagged unions. A tagged union is written in JSON as an object whose `type` property names the variant, such as `{"type": "place", "item": "red jar", "slot": 0}`.

## The four operations

The rules implement four operations. Parlando calls them in a fixed pattern: `init` once when a session starts, then the views, completion, and metadata after every accepted action.

**`init(config, seed)`** creates the initial state from the validated configuration and the session's seed. It may refuse the configuration, in which case the session cannot start.

**`step(actor, action)`** applies one action by one role. It either rejects the action with a short **rejection code**, or changes the state and returns the observation of each role.

**`view_a()` and `view_b()`** compute each role's view from the current state.

**`completion()`** returns the result once the game has ended and nothing while it is running. As soon as it returns a value, Parlando ends the session. **`metadata()`** optionally returns information about the most recent accepted action.

## Python and Rust side by side

The Python SDK expresses each declaration as a frozen dataclass and the game as a subclass of `Game`. The Rust SDK expresses each declaration as a type that derives `GameValue` and the game as an implementation of the `Game` trait. Both versions of Pantry below behave identically. The Python version is [`games/pantry/game.py`](../../../games/pantry/game.py).

### Declarations

```python
# Python
from parlando_game_sdk import Game, Observed, Rejection, Role, U8, mechanics, variant

@dataclass(frozen=True)
class Config:
    slots: U8

@variant("place")
@dataclass(frozen=True)
class Place:
    item: str
    slot: U8

@variant("clear")
@dataclass(frozen=True)
class Clear:
    slot: U8

@variant("finish")
@dataclass(frozen=True)
class Finish:
    pass

Action = Place | Clear | Finish

@dataclass(frozen=True)
class BuilderView:
    shelf: list[str | None]
    items: list[str]
```

```rust
// Rust
use parlando_game_sdk::{export, Game, GameValue, Observed, Rejection, Role};

#[derive(GameValue)]
pub struct Config {
    slots: u8,
}

#[derive(GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Action {
    Place { item: String, slot: u8 },
    Clear { slot: u8 },
    Finish,
}

#[derive(Debug, PartialEq, GameValue)]
pub struct BuilderView {
    shelf: Vec<Option<String>>,
    items: Vec<String>,
}
```

In Python, `U8` and `U64` declare unsigned integers, and a plain `int` is a signed 64-bit integer. In Rust, the `#[serde(...)]` attributes determine the JSON names. The derive supports `tag`, `content`, `rename`, and `rename_all`, and it rejects attributes that would change the shape of the value in ways the schema cannot describe. The Rust crate does not need a dependency on `serde` for this.

### The game type

```python
# Python
@dataclass
class Pantry(Game[Config, Action, DirectorView, BuilderView, ShelfChanged, None, Outcome, Progress]):
    target: list[str]
    shelf: list[str | None]
    moves: int
    finished: bool
```

```rust
// Rust
impl Game for Pantry {
    type Config = Config;
    type Action = Action;
    type ViewA<'a> = DirectorView;
    type ViewB<'a> = BuilderView;
    type ObservationA = ShelfChanged;
    type ObservationB = ();
    type Completion<'a> = Outcome;
    type Metadata<'a> = Progress;
    // operations follow
}
```

The Python type arguments are in the order configuration, action, view A, view B, observation A, observation B, completion, metadata. The Rust views, completion, and metadata take a lifetime parameter so that they can borrow from the state instead of copying it. Owned types, as here, are also allowed.

### Applying an action

```python
# Python
def step(self, actor: Role, action: Action) -> Observed[ShelfChanged, None]:
    if actor != Role.B:
        raise Rejection("director_cannot_act")
    ...
    self.moves += 1
    return Observed(a=ShelfChanged(slot=action.slot))
```

```rust
// Rust
fn step(&mut self, actor: Role, action: Action) -> Result<Observed<ShelfChanged, ()>, Rejection> {
    if actor != Role::B {
        return Err(Rejection::new("director_cannot_act"));
    }
    // ...
    self.moves += 1;
    Ok(Observed::none().with_a(ShelfChanged { slot }))
}
```

A rejection carries a code, which the participant interface receives as the result of `act` and Parlando records. An accepted action returns `Observed` with an observation for role A, role B, both, or neither.

### Exporting the game

```python
# Python: the module-level name must be Mechanics
Mechanics = mechanics(Pantry)
```

```rust
// Rust
export!(Pantry);
```

`parlando new NAME --lang python` and `parlando new NAME --lang rust` create projects that are already set up to build these exports. A Python project names its module in `game.yaml` under `python.module`. A Rust project builds a `cdylib` crate named in `cargo_manifest`. See [Game and agent manifests](../../reference/manifests.md).

## Views and observations

A view must be a function of the state alone. An observation describes one transition and may depend on the action. Report what a player notices about an action through its observation, rather than by storing the last action in the state and putting it in the view.

After an accepted action, the acting role always receives its new view and its observation, if any. The other role is notified only if the rules gave it an observation or its view changed. A partner action that does neither is invisible to it. Neither role ever receives the action itself.

When a participant reloads the page or reconnects, Parlando restores the current view but not past observations. Anything that a player must still see after a reload belongs in the view. In Pantry, the Director's view contains the move count for this reason, whereas the highlight of the most recently changed slot, which comes from the observation, is transient.

## Rules that make sessions reproducible

Parlando reconstructs sessions from their configuration, seed, and accepted actions. It uses this reconstruction for the dashboard's replay and when a game instance has to be recreated. The reconstruction is only faithful if the rules satisfy three conditions.

**Draw all randomness from the seed.** Create a random number generator from the seed in `init` and keep it in the state. Do not use global random functions, the clock, or any other source of variation. The component has no access to the clock, files, the network, or environment variables in any case.

**Reject without side effects.** Check every condition before changing anything. A rejected action must leave the state, including the random number generator, exactly as it was.

**Keep the rules free of hidden state.** All state belongs to the game instance. Each session gets its own instance, and module-level variables must not carry information between calls in a way that the seed and actions do not determine.

A game that cannot satisfy these conditions, for example because it embeds a nondeterministic model, can return a **checkpoint** from `checkpoint()`, an opaque byte string containing the complete state. Parlando stores checkpoints with the session and restores them with `restore()` instead of replaying actions. Games that are deterministic do not need checkpoints.

## Record what the analysis needs

The research export contains every action, every message, the completion, and the metadata of each action, but not the views. Information that exists only in the state, such as a hidden target, does not appear in the export unless the rules put it in the completion or the metadata. Decide during development which quantities the analysis needs, and record them:

- in the **completion**, values that describe the whole session, such as the score and the solution, once revealing them can no longer affect play;
- in the **metadata**, values that describe each action, such as whether a move was correct.

Metadata is never shown to the players, so it may contain information that would be private during play.

For diagnostics that do not belong to any single action, such as the random draw that set up a round, the rules can write free text to the session's research log with `log(text)` from the SDK. Log entries appear in the export as `log` events with source `game`. Because the host discards log calls while it replays a session, each turn is logged once. The participant interface has a corresponding `snapshot.log(text)` for events in the browser, such as which part of the instructions a participant opened. See [What the data looks like](../../overview/what-the-data-looks-like.md).

## Resource limits

Each call into the rules runs with a budget of 50 million fuel units, a deterministic measure of executed instructions. A call that exceeds the budget fails, and Parlando ends the session as a technical failure. Each payload may be up to 8 MiB and nest at most 64 levels deep. These limits are generous for turn-based games. A host operator can disable fuel metering with `parlando serve --wasm-metering none`, which speeds up computation-heavy games but allows a faulty game to occupy a worker indefinitely.

## Next steps

- [Test a game](test-a-game.md) checks the rules with unit tests and scenarios.
- [Make a game configurable](make-a-game-configurable.md) explains the configuration type in more depth.
- The [Python Game SDK](../../reference/python-game-sdk.md) and [Rust Game SDK](../../reference/rust-game-sdk.md) references list the complete APIs.
