# Test a game

Errors in a game are expensive once data collection has begun: participants are paid for sessions that cannot be analyzed, and a fix changes the instrument in the middle of a study. Parlando's tooling therefore supports testing at three levels, from fast checks of individual rules to complete sessions through the host. This guide describes each level and what it can establish.

## Unit tests

Unit tests call the rules directly, without WebAssembly. They are the fastest way to check individual rules and are run by `parlando test` before anything else.

- In a Python project, `parlando test` runs `unittest` discovery on the `tests/` directory. Tests import the game module and the SDK as ordinary Python modules.
- In a Rust project, it runs `cargo test`. Tests live in the crate as usual.

Three properties deserve a test in every game, because they are easy to break and hard to see in a pilot. Each role's view must contain exactly the information intended for it. Each rejected action must leave the state unchanged. The same seed must produce the same initial state.

## Scenarios

A scenario is a scripted session in `scenarios.yaml`, listed under `scenarios` in `game.yaml`. `parlando test` compiles the component and runs each scenario through the same WebAssembly interface that the host uses. For every step, it compares both roles' complete views, the notices each role receives, and the completion with the values you wrote down. It also replays the session from the seed at steps marked `recover: true` and checks that the replay matches the live session.

Scenarios catch problems that unit tests cannot: a view field that cannot be encoded, a mismatch between the declared types and the values the rules produce, an action whose JSON form the rules do not accept, and nondeterminism. A scenario that exercises an accepted action, a rejected action, both role views, a recovery point, and the completion covers the contract with the host. See the [scenario file reference](../../reference/scenario-files.md) for the format and [chapter 4 of the tutorial](../../tutorial/4-test-the-game.md) for an example.

## Package checks

`parlando build` writes the package. `parlando check --package dist/NAME-VERSION.zip` loads it with the host's own loader and reports whether the host would accept it. Run the check on the exact ZIP you intend to upload.

## Sessions through the host

The remaining questions can only be answered by playing. Deploy the package to a local host, start a local preview, and play both roles in two browser profiles. Check the instructions and controls, what each role sees at each point, what happens when a player reloads the page or closes it, how long a session takes, and that the final screen and the export contain what the analysis needs. A practice agent, as in [chapter 6 of the tutorial](../../tutorial/6-add-a-practice-partner.md), lets one person pilot alone. An agent–agent run with simple agents exercises many seeds quickly. See [Evaluate agents without participants](../agents/evaluate-agents-without-participants.md).

[Pilot an experiment and open intake](../run/pilot-and-open-intake.md) lists the checks to make before admitting participants.

## Command summary

```sh
parlando test                                   # unit tests and scenarios
parlando build                                  # write dist/NAME-VERSION.zip
parlando check --package dist/NAME-VERSION.zip  # validate the package as the host would
```

All three accept `--json` for use in continuous integration, and `--manifest PATH` to select a manifest other than `game.yaml` in the current directory.
