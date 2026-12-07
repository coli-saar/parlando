# 4. Test the game

A game that misbehaves during data collection costs participants' time and produces sessions that cannot be used. Parlando therefore supports testing the rules at two levels before any participant sees them. **Unit tests** exercise the Python class directly and are quick to write and run. **Scenarios** play a scripted sequence of actions through the compiled WebAssembly component, exactly as the host will run it, and check every view, observation, and completion along the way. This chapter writes both and builds the package.

## Unit tests

`parlando test` runs the tests in the project's `tests/` directory with Python's `unittest` module. They import the game module and call its methods without any Parlando host. Replace `tests/test_game.py` with tests for the properties that matter most. The complete file is [`games/pantry/tests/test_game.py`](../../games/pantry/tests/test_game.py).

```python
import unittest

from game import Clear, Config, Finish, Pantry, Place, ShelfChanged
from parlando_game_sdk import Observed, Rejection, Role


class PantryTest(unittest.TestCase):
    def test_target_depends_only_on_seed(self) -> None:
        """The same seed always draws the same target."""
        self.assertEqual(Pantry.init(Config(3), 7).target, Pantry.init(Config(3), 7).target)
        self.assertEqual(len(Pantry.init(Config(4), 7).target), 4)

    def test_builder_moves_are_noticed_but_not_shown(self) -> None:
        """The Director learns which slot changed, not which item went there."""
        game = Pantry.init(Config(3), 0)
        self.assertEqual(game.step(Role.B, Place("red jar", 1)), Observed(a=ShelfChanged(1)))
        self.assertEqual(game.view_a().builder_moves, 1)
        self.assertEqual(game.view_b().shelf, [None, "red jar", None])

    def test_rejections_leave_state_unchanged(self) -> None:
        """Invalid moves raise a rejection code and change nothing."""
        game = Pantry.init(Config(2), 0)
        for actor, action, code in (
            (Role.A, Place("red jar", 0), "director_cannot_act"),
            (Role.B, Place("red jar", 5), "invalid_slot"),
            (Role.B, Clear(0), "slot_empty"),
            (Role.B, Finish(), "shelf_incomplete"),
        ):
            with self.subTest(code=code), self.assertRaisesRegex(Rejection, f"^{code}$"):
                game.step(actor, action)
        self.assertEqual(game.view_b().shelf, [None, None])
        self.assertEqual(game.moves, 0)
```

The second test checks the information boundary: the Director's observation names the slot and nothing else. The third test checks that rejected actions leave the state untouched. Both properties are easy to break by accident and hard to notice in a pilot.

## Scenarios

A scenario starts a session with a fixed seed and configuration, applies a list of actions, and states after each action what both roles must see. `parlando test` compiles the component and runs every scenario in `scenarios.yaml` through the same WebAssembly interface that the host uses. A scenario therefore also catches errors in the data declarations, such as a view field that cannot be encoded.

Find the target for a seed with a short Python session (seed 0 with two slots gives `blue tin, green tin`), then write the scenario. The complete file is [`games/pantry/scenarios.yaml`](../../games/pantry/scenarios.yaml); the following excerpt shows its structure.

```yaml
- name: Builder fills a two-slot shelf after rejected moves
  seed: 0
  config: { slots: 2 }
  initial:
    a: &director0 { target: [blue tin, green tin], builder_moves: 0 }
    b: &empty
      shelf: [null, null]
      items: &items [red jar, red tin, blue jar, blue tin, green jar, green tin]
  steps:
    - actor: A
      action: { type: place, item: blue tin, slot: 0 }
      reject: director_cannot_act
      expect: { a: *director0, b: *empty }
    - actor: B
      action: { type: place, item: blue jar, slot: 0 }
      expect:
        a: { target: [blue tin, green tin], builder_moves: 1 }
        b: { shelf: [blue jar, null], items: *items }
      notices:
        a: { observation: { slot: 0 } }
        b: {}
    - actor: B
      action: { type: place, item: blue tin, slot: 0 }
      recover: true
      expect:
        a: { target: [blue tin, green tin], builder_moves: 2 }
        b: { shelf: [blue tin, null], items: *items }
```

Each step names the `actor` and the `action` in its JSON form. `reject` states the expected rejection code. `expect` states both roles' complete views after the step and, at the end of the game, the `completion`. `notices` states what each role is sent about an accepted action: `{observation: ...}` for an observation, `{}` for a new view without an observation, and `null` when the role is not notified at all. `recover: true` additionally rebuilds the session from its seed and accepted actions at that point and checks that the result is identical. This verifies that the game is deterministic. YAML anchors (`&name`) and aliases (`*name`) avoid repeating long values. The [scenario reference](../reference/scenario-files.md) describes the format completely.

## Run the tests and build

```sh
parlando test
```

```text
Ran 4 tests in 0.001s

OK
Component built successfully
Tests finished for pantry.
Native tests: passed
Component scenarios passed: 1
```

A failing scenario reports the step, the role, and the difference between the expected and the actual value.

When the tests pass, build the package and validate it with the same loader that the host uses:

```sh
parlando build
parlando check --package dist/pantry-0.1.0.zip
```

`parlando build` compiles the rules, builds the interface with Vite, and writes `dist/pantry-0.1.0.zip`. `parlando check` reports `Package check passed for pantry.` if the host would accept the package.

## Next

[5. Run a pilot](5-run-a-pilot.md)
