# Example games

The repository contains four complete, tested example games. They illustrate different kinds of task, different distributions of knowledge and capability between the roles, and different ways of building the participant interface. Each can be built and installed on a host as it is, and each is a starting point for a game of one's own.

| Game | Roles | What the players must coordinate | Language | Agent |
| --- | --- | --- | --- | --- |
| [Pantry](../../games/pantry) | Director and Builder | An arrangement of similar items that only the Director sees | Python | Remote agents (Python), see below |
| [Night Freight](../../games/night-freight) | Routing and Freight dispatchers | A timetable of engine trips and station jobs | Rust | Night Freight Routing partner |
| [Counterweight Hotel](../../games/counterweight-hotel) | Guests in two counterweighted rooms | Movements of two lifts that depend on each other | Rust | Hotel porter |
| [The Great Tree](../../games/great-tree) | Crown and Root | A hidden mapping between limbs and roots | Rust | Scripted Root agents |

## Pantry

Pantry is the game of the [tutorial](../tutorial/README.md). The Director sees a target arrangement of items on a shelf; the Builder sees the shelf and the items but not the target. The items come in pairs that share a color or a kind, such as a red jar and a red tin, so that an underspecified description is ambiguous. The game is small enough to be read in full, and it demonstrates the features that most studies need: an asymmetric information structure, an observation that tells one role what the other did without revealing the action, metadata that records the task-relevant quantity of each move, and a completion that contains the target and the result.

![The two roles of Pantry side by side: the Director sees the target, the Builder the shelf and the items.](../images/screenshots/pantry-both-roles.png)

The directory also contains three agents (a scripted practice Builder, a scripted Director, and a Builder that uses a language model), an agent–agent run file, and two analysis scripts. They are used in [Write an agent](../guides/agents/write-an-agent.md), [Use a language model as a player](../guides/agents/use-a-language-model-as-a-player.md), and [Evaluate agents without participants](../guides/agents/evaluate-agents-without-participants.md).

## Night Freight

Night Freight is modelled on the task of the TRAINS corpus. Two dispatchers plan a day of freight movements on a small railway. The Routing dispatcher plans where each engine travels and knows the travel times and closed tracks; the Freight dispatcher plans what happens in the stations and knows the orders, the cars, and the handling times. Neither can make a plan alone, and the plans must agree on times. The game elicits negotiation, proposals, and reasoning about time.

## Counterweight Hotel

Two guests occupy rooms that hang from the same cable as counterweights to each other: when one room rises, the other descends. Both must bring their rooms to a bridge and leave together. The game elicits joint planning under a physical constraint that couples the players' actions.

## The Great Tree

Crown warms the limbs of a tree; Root opens its roots. Which root feeds which limb is hidden, and the players must discover it together. The directory contains an example agent–agent run file.

## Building an example

Each game's README describes how to build and install it. The Rust games require Rust's `wasm32-unknown-unknown` target, `wasm-tools`, Python 3, and Node.js, and are built with their `build.sh` scripts, which also build the agent. Pantry is built with `parlando build` as described in [chapter 4 of the tutorial](../tutorial/4-test-the-game.md).
