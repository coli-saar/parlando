# 2. Write the rules

This chapter implements Pantry's rules in Python with the Parlando Game SDK. The rules are a class with typed declarations for the configuration, the action, the two views, the two observations, and the completion. The SDK derives the wire format and the schema that Parlando needs from these declarations, so the code contains only the logic of the game.

## Create the project

Create a Python game project and the environment for its build tool:

```sh
parlando new pantry --lang python
cd pantry
python3 -m venv .venv
.venv/bin/python -m pip install componentize-py==0.25.1
```

`parlando new` copies a working starter game, Beacon Relay, into `game.py`, together with a test file, a scenario, and a participant interface. It also places a copy of the Python Game SDK under `vendor/` and records its location in `game.yaml`. `componentize-py` is the tool that compiles Python code into a WebAssembly component. `parlando build` looks for it in the project's `.venv` directory.

Open `game.yaml` and change the display name:

```yaml
id: pantry
name: Pantry
version: 0.1.0
python:
  module: game
  sdk_path: "vendor/parlando-python-sdk"
client_project: client
scenarios: scenarios.yaml
```

The `id` is the game ID that appears in URLs and must stay stable. The `name` is shown to participants and in the dashboard. The version is yours to manage. Increase it when you change the rules or the interface.

Replace the contents of `game.py` with the code developed in the rest of this chapter. The complete file is [`games/pantry/game.py`](../../games/pantry/game.py).

## Declare the data types

Every value that crosses the boundary between the rules and Parlando is declared as a frozen dataclass. The SDK supports booleans, integers, floats, strings, lists, dictionaries with string keys, optional values (`X | None`), nested dataclasses, and tagged unions of dataclasses. `U8` and `U64` declare unsigned integers.

```python
from dataclasses import dataclass
import random

from parlando_game_sdk import Game, Observed, Rejection, Role, U8, mechanics, variant

ITEMS = ("red jar", "red tin", "blue jar", "blue tin", "green jar", "green tin")
"""The item pool. Every item has a twin that differs in one property."""


@dataclass(frozen=True)
class Config:
    """Experiment settings: the number of shelf slots, from 2 to 5."""

    slots: U8
```

The `Config` class describes the settings that an experimenter enters for this game in the dashboard, under **Game configuration**. Parlando validates the entered YAML against this declaration before saving it.

An action can take one of several forms. Each form is a dataclass marked with `@variant`, and the action type is the union of the forms:

```python
@variant("place")
@dataclass(frozen=True)
class Place:
    """Put an item into a slot. An item that is already on the shelf moves."""

    item: str
    slot: U8


@variant("clear")
@dataclass(frozen=True)
class Clear:
    """Take the item out of a slot."""

    slot: U8


@variant("finish")
@dataclass(frozen=True)
class Finish:
    """Declare the shelf finished. This ends the game."""


Action = Place | Clear | Finish
```

In JSON, a variant is an object whose `type` property names the form. The participant interface will submit `{"type": "place", "item": "red jar", "slot": 0}`, and the SDK decodes it to `Place(item="red jar", slot=0)` before the rules see it. Slots are numbered from 0 in the data and from 1 on screen.

The views, the observation, the metadata, and the completion follow the design from [chapter 1](1-design-the-game.md):

```python
@dataclass(frozen=True)
class DirectorView:
    """The Director sees the target and how often the Builder has changed the shelf."""

    target: list[str]
    builder_moves: U8


@dataclass(frozen=True)
class BuilderView:
    """The Builder sees the shelf and the item pool, never the target."""

    shelf: list[str | None]
    items: list[str]


@dataclass(frozen=True)
class ShelfChanged:
    """What the Director notices of a Builder move: which slot changed, not how."""

    slot: U8


@dataclass(frozen=True)
class Progress:
    """Recorded with every accepted action: how many slots match the target now."""

    correct_slots: U8


@dataclass(frozen=True)
class Outcome:
    """The final score, with the target and the shelf for later analysis."""

    correct: U8
    slots: U8
    moves: U8
    target: list[str]
    shelf: list[str]
```

## Implement the game

The game class subclasses `Game` and names its eight types as type arguments, in this order: configuration, action, view of A, view of B, observation of A, observation of B, completion, and metadata. A type that the game never produces is given as `None`. Pantry gives the Builder no observation.

```python
@dataclass
class Pantry(Game[Config, Action, DirectorView, BuilderView, ShelfChanged, None, Outcome, Progress]):
    """Owns the target, the shelf, and the move count of one session."""

    target: list[str]
    shelf: list[str | None]
    moves: int
    finished: bool
```

The instance variables are the session's state. Parlando creates one instance per session, and no other session can access it.

### Start a session

`init` receives the validated configuration and the session's seed, and returns the initial state. Raising `Rejection` in `init` refuses to start the session with that configuration.

```python
    @classmethod
    def init(cls, config: Config, seed: int) -> "Pantry":
        """Draw a target arrangement from the recorded seed."""
        if not 2 <= config.slots <= 5:
            raise Rejection("slots_out_of_range")
        target = random.Random(seed).sample(ITEMS, config.slots)
        return cls(target=target, shelf=[None] * config.slots, moves=0, finished=False)
```

All randomness must come from the seed. Here a `random.Random` instance seeded with it draws the target. Using the module-level `random` functions, the clock, or any other source of variation would make sessions impossible to replay.

### Apply an action

`step` receives the acting role and the decoded action. It either raises `Rejection` with a code, leaving the state untouched, or changes the state and returns an `Observed` value that says what each role noticed.

```python
    def step(self, actor: Role, action: Action) -> Observed[ShelfChanged, None]:
        """Apply a Builder move, or reject it without changing anything."""
        if self.finished:
            raise Rejection("already_finished")
        if actor != Role.B:
            raise Rejection("director_cannot_act")
        if isinstance(action, Finish):
            if None in self.shelf:
                raise Rejection("shelf_incomplete")
            self.finished = True
            return Observed()
        if action.slot >= len(self.shelf):
            raise Rejection("invalid_slot")
        if isinstance(action, Place):
            if action.item not in ITEMS:
                raise Rejection("unknown_item")
            if action.item in self.shelf:
                self.shelf[self.shelf.index(action.item)] = None
            self.shelf[action.slot] = action.item
        else:
            if self.shelf[action.slot] is None:
                raise Rejection("slot_empty")
            self.shelf[action.slot] = None
        self.moves += 1
        return Observed(a=ShelfChanged(slot=action.slot))
```

The method checks every condition before it modifies anything. This ordering is required: a rejected action must leave the state exactly as it was, or a replay of the session would diverge from what the participants saw.

`Observed(a=...)` gives role A an observation and role B none. `Observed()` gives neither role an observation. Both roles still receive their new views after every accepted action.

### Project the views, the completion, and the metadata

`view_a` and `view_b` compute each role's view from the state. `completion` returns the outcome once the game has ended, and `None` while it is still running. `metadata` returns the value that Parlando records with the most recent accepted action.

```python
    def view_a(self) -> DirectorView:
        """Project the Director's view."""
        return DirectorView(target=list(self.target), builder_moves=self.moves)

    def view_b(self) -> BuilderView:
        """Project the Builder's view."""
        return BuilderView(shelf=list(self.shelf), items=list(ITEMS))

    def completion(self) -> Outcome | None:
        """Report the score once the Builder has finished."""
        if not self.finished:
            return None
        return Outcome(correct=self._correct(), slots=len(self.target), moves=self.moves,
                       target=list(self.target), shelf=list(self.shelf))

    def metadata(self) -> Progress:
        """Record the number of correct slots after each accepted action."""
        return Progress(correct_slots=self._correct())

    def _correct(self) -> int:
        """Count the slots whose item matches the target."""
        return sum(1 for have, want in zip(self.shelf, self.target) if have == want)
```

Parlando calls these methods after `init` and after every accepted action. As soon as `completion` returns a value, the session ends. The views are delivered to the players. The completion is delivered to both players and stored. The metadata is stored with the action but never delivered to a player.

### Export the game

The last line of the module turns the class into the WebAssembly export that Parlando loads:

```python
Mechanics = mechanics(Pantry)
```

The name `Mechanics` is required. `componentize-py` looks for it when it compiles the module.

## Next

[3. Build the participant interface](3-build-the-interface.md)
