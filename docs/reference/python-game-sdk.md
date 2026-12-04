# Python game SDK

The package `parlando-game-sdk` (import name `parlando_game_sdk`) is used to write a game's rules in Python. `parlando build` compiles the module named in `game.yaml` under `python.module` into a WebAssembly component with `componentize-py` 0.25.1. [Write the game rules](../guides/build/write-the-game-rules.md) introduces the concepts; this page lists the API of version 0.8.0.

```python
from parlando_game_sdk import Game, Observed, Rejection, Role, U8, U64, log, mechanics, variant
```

## `Game`

```python
class Game(Generic[Config, Action, ViewA, ViewB, ObservationA, ObservationB, Completion, Metadata])
```

The base class of a game. A game is a subclass that fixes the eight type parameters and holds the mutable state of one session. Use `None` for a type the game never produces, for example an observation that one role never receives.

| Method | Required | Meaning |
| --- | --- | --- |
| `init(cls, config, seed) -> Self` | yes (class method) | Create the state of a new session from the decoded configuration and the session seed. Raise `Rejection` for an invalid configuration. |
| `step(self, actor, action) -> Observed` | yes | Apply an action of `actor`. Raise `Rejection` before changing the state to refuse it. Return what each role observes. |
| `view_a(self) -> ViewA` | yes | Role A's view of the current state |
| `view_b(self) -> ViewB` | yes | Role B's view of the current state |
| `completion(self) -> Completion \| None` | no | The completion record once the game has ended; `None` while it is running. Default: `None`. |
| `metadata(self) -> Metadata \| None` | no | Metadata about the most recent accepted action, exported as `transition_metadata`. Default: `None`. |
| `checkpoint(self) -> bytes \| None` | no | A complete snapshot of the state. Default: `None`, in which case the host restores a session by replaying its actions from the seed. |
| `restore(cls, checkpoint) -> Self` | no (class method) | Rebuild the state from a snapshot produced by `checkpoint` |

Views must depend only on the state. Everything that depends on randomness must be derived from `seed`, for example with `random.Random(seed)`, so that replaying the actions reproduces the session.

## `Observed`

```python
Observed(a=None, b=None)
Observed.none()
```

What each role perceives of an accepted action. A field left as `None` means that the role perceives nothing; the host then notifies that role only if its view changed. The acting role is always notified.

## `Rejection`

```python
raise Rejection("shelf_incomplete")
```

An expected refusal with a stable code. The code is returned to the participant interface as the result of the action, recorded in the session log, and delivered to agents as `rejection_code`. Use short snake-case codes.

## `Role`

`Role.A` and `Role.B`.

## `mechanics`

```python
Mechanics = mechanics(Pantry)
```

Creates the component export. The module named in `game.yaml` must bind the result to the top-level name `Mechanics`.

## `log`

```python
log(f"dealt {card} to {actor}")
```

Writes text to the session's research log from any `Game` method. The entry is exported as a `log` event with source `game`. The call never raises and has no size limit; it returns `False` only when the session's log has already closed. When the host rebuilds a session by replaying its actions, it discards the log calls made during the replay, so each turn is logged once. In native tests, `log` discards the text.

A Python game built with SDK 0.8.0 requires a host running Parlando 0.8.0 or later, whether or not it calls `log`.

## Declaring types

The eight types are declared with ordinary Python annotations. The declaration determines both the encoding and the schema that the host and the agent tooling read from the game.

| Annotation | Schema type | JSON form |
| --- | --- | --- |
| `None` | null | `null` |
| `bool` | bool | `true` / `false` |
| `int` | signed 64-bit integer | number |
| `U8`, `U64` | unsigned integer with maximum 255 or 2⁶⁴−1 | number |
| `float` | 64-bit float | number |
| `str` | string | string |
| `X \| None` | option | value or `null` |
| `list[X]`, `tuple[X, ...]` | list | array |
| `tuple[X, Y, ...]` | tuple | array of fixed length |
| `dict[str, X]` | map | object |
| a `@dataclass` | struct | object with the fields in declaration order |
| a union of `@variant` dataclasses | tagged union | object with a tag property |

`@variant(name, tag="type")` marks a dataclass as an alternative of a tagged union. All alternatives of a union must use the same tag. A variant without fields is a unit alternative:

```python
@variant("place")
@dataclass(frozen=True)
class Place:
    item: str
    slot: U8

@variant("finish")
@dataclass(frozen=True)
class Finish:
    pass

Action = Place | Finish        # {"type": "place", "item": "blue tin", "slot": 0} or {"type": "finish"}
```

Recursive types, `InitVar` fields, and fields excluded from the constructor are not supported.

## `Codec`

```python
codec = Codec(Action)
codec.encode(value) -> bytes
codec.decode(payload) -> value
codec.schema() -> dict
```

Encodes and decodes values of a declared type in the compact wire format. Games do not normally need it; it is useful in tests. Malformed input raises `WireError`.

## Testing without a build

`Session(GameClass)` runs a game natively, without compiling it, with the same `init`, `step`, and `restore` operations as the host. For behavioral tests across the boundary, prefer [scenario files](scenario-files.md), which `parlando test` runs against the compiled component.
