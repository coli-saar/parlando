# The Parlando tutorial

This tutorial builds a complete Parlando game, runs it with two players and with an agent, and analyzes the recorded sessions. It takes a few hours if you type everything yourself. The finished code is in [`games/pantry`](../../games/pantry), so you can also read along and run the finished version.

The tutorial assumes that you have worked through [Getting started](../getting-started.md) and read [How Parlando works](../overview/how-parlando-works.md).

## The game

The tutorial game is **Pantry**, an instruction-giving task in the tradition of referential communication experiments. Two players arrange items on a shelf.

- The **Director** (role A) sees a target arrangement but cannot touch the shelf.
- The **Builder** (role B) sees the shelf and six items and can place, move, and remove items, but cannot see the target.

The items come in similar pairs. There is a red jar and a red tin, a blue jar and a blue tin, and so on. An instruction such as "the red one goes first" is therefore ambiguous, and the players have to resolve the ambiguity in conversation. When the Builder declares the shelf finished, the game reports how many slots match the target.

| | Director (A) | Builder (B) |
| --- | --- | --- |
| Sees | The target arrangement and how many moves the Builder has made | The current shelf and the six items |
| Can do | Nothing in the game; talks | Place an item in a slot, clear a slot, declare the shelf finished |
| Notices of the partner's moves | Which slot changed, but not what was put there | Nothing (the Director has no moves) |

![The Director's screen (left) shows the target shelf, and the Builder's screen (right) shows the shelf being filled. Both show the same conversation.](../images/screenshots/pantry-both-roles.png)

## Chapters

1. [Design the game](1-design-the-game.md): translate the task into roles, views, observations, actions, and a completion.
2. [Write the rules](2-write-the-rules.md): implement the rules in Python with the Parlando Game SDK.
3. [Build the participant interface](3-build-the-interface.md): render each role's view in React and place the chat beside the board.
4. [Test the game](4-test-the-game.md): write unit tests and a scenario, and build the package.
5. [Run a pilot](5-run-a-pilot.md): deploy to a local host, configure an experiment, and play both roles.
6. [Add a practice partner](6-add-a-practice-partner.md): write a simple Builder agent in Python and play against it.
7. [Collect and analyze sessions](7-collect-and-analyze.md): open official intake, export the corpus, and relate messages to moves in Python.

## What you need

- The tools from [Getting started](../getting-started.md): Rust, the `wasm32-unknown-unknown` target, `wasm-tools`, Node.js 22 or later, and the `parlando` command.
- Python 3.10 or later.
- A modern browser in which you can open two independent profiles, for example a normal and a private window.

The game rules are written in Python because Python is the language most researchers know. Parlando's Rust SDK provides the same interface; [Write the game rules](../guides/build/write-the-game-rules.md) shows both side by side.
