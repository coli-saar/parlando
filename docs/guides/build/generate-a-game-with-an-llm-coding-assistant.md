# Generate a game with an LLM coding assistant

Parlando includes a skill for LLM coding assistants such as Claude Code and Codex. A skill is a set of instructions that the assistant loads when a task matches its description. Given a description of the rules, the `generate-parlando-game` skill guides the assistant through creating the project with `parlando new`, implementing the rules and the participant interface, writing tests and scenarios, optionally adding an agent, and validating the package. The result is an ordinary Parlando project, which you can read, test, and change like one you wrote yourself.

![An assistant session using generate-parlando-game to build Beacon Relay, with passing native tests, a passing component scenario, and a verified game package.](../../images/screenshots/game-skill.png)

## Install the skill

The skill is in [`skills/generate-parlando-game`](../../../skills/generate-parlando-game) in the Parlando repository. Copy that directory to the location where your assistant looks for skills. For Claude Code, this is `.claude/skills/` in your project or `~/.claude/skills/` for all projects. The directory also contains an agent definition for Codex in `agents/openai.yaml`. The assistant needs the `parlando` command and the build tools described in [Getting started](../../getting-started.md).

## Describe the game

The skill implements the specification you give it and asks questions only when a missing rule blocks the implementation. It leaves decisions about goals, scoring, difficulty, and the participant experience to you. The quality of the result therefore depends on the precision of the specification. Describe the game in the terms that Parlando uses:

- the two roles and what each is called;
- the state, including what is drawn at random;
- each role's view: what it may know at every point;
- the actions, who may take them, and when they are illegal;
- what each role notices of the other's actions;
- when the game ends, and what the completion should contain, including anything the analysis needs;
- the configuration options an experiment should be able to set;
- whether to write the rules in Rust or Python (the skill defaults to Rust);
- what the participant interface should look like.

The summary table in [chapter 1 of the tutorial](../../tutorial/1-design-the-game.md#summary) is a good format.

## Review the result

Treat the generated game as you would a colleague's code. Read the rules and compare each view with your specification, paying particular attention to information that one role must not see. Read the scenarios: they encode the assistant's understanding of the game. Run `parlando test` yourself, and play both roles in a local preview before using the game in a study.

## Next steps

- [Test a game](test-a-game.md)
- [Write the game rules](write-the-game-rules.md)
