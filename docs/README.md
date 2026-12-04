# <img src="images/brand/parlando-wordmark.svg" width="220" alt="Parlando">

Parlando is a platform for running dialogue-game experiments in the web browser. Two players share a task. Each player sees only part of the situation, and they talk or type to each other to complete it. A player can be a human participant or a software agent. Parlando records what the players said alongside what they did, so the resulting corpus relates each utterance to the game state in which it was produced.

This documentation is written for researchers who use Parlando to collect dialogue data. They also often write the games and agents for their own studies. It assumes that you know how to design and run an experiment, and it explains what Parlando contributes at each stage of that work.

## Where to start

| If you want to | Read |
| --- | --- |
| Understand what Parlando does and how it is organized | [What Parlando is](overview/what-parlando-is.md) and [How Parlando works](overview/how-parlando-works.md) |
| See a game running within a few minutes | [Getting started](getting-started.md) |
| Build a complete game, pilot it, and analyze the data | [The Parlando tutorial](tutorial/README.md) |
| Look up a command, a configuration field, or an export column | [Reference](#reference) |

## The documentation follows the course of a study

![The course of a Parlando study, from building a game to analyzing its corpus. Each stage names the documentation section that covers it.](images/diagrams/study-lifecycle.svg)

A Parlando study passes through four stages: building the game and any agents, preparing the experiment, collecting sessions, and analyzing the corpus. The guides are grouped by those stages. Each guide treats one task and assumes that you have read [How Parlando works](overview/how-parlando-works.md).

**Overview**

- [What Parlando is](overview/what-parlando-is.md): the kinds of studies Parlando supports and the limits of what it does.
- [How Parlando works](overview/how-parlando-works.md): games, experiments, sessions, roles, views, observations, and messages.
- [What the data looks like](overview/what-the-data-looks-like.md): an annotated excerpt from a real export.
- [Example games](overview/example-games.md): the games in this repository and the kinds of dialogue they elicit.

**Build a game**

- [Write the game rules](guides/build/write-the-game-rules.md)
- [Build the participant interface](guides/build/build-the-participant-interface.md)
- [Style the participant interface](guides/build/style-the-participant-interface.md)
- [Make a game configurable](guides/build/make-a-game-configurable.md)
- [Test a game](guides/build/test-a-game.md)
- [Package a game](guides/build/package-a-game.md)
- [Generate a game with an LLM coding assistant](guides/build/generate-a-game-with-an-llm-coding-assistant.md)
- [Write a game in another language](guides/build/write-a-game-in-another-language.md)

**Build an agent**

- [Write an agent](guides/agents/write-an-agent.md)
- [Use a language model as a player](guides/agents/use-a-language-model-as-a-player.md)
- [Let agents converse in typed chat and speech](guides/agents/dialogue-and-speech.md)
- [Control when an agent acts](guides/agents/control-when-an-agent-acts.md)
- [Evaluate agents without participants](guides/agents/evaluate-agents-without-participants.md)
- [Train an agent with reinforcement learning](guides/agents/train-with-reinforcement-learning.md)

**Prepare and run an experiment**

- [Run Parlando on a server](guides/run/run-parlando-on-a-server.md)
- [Install games and agents on a host](guides/run/install-games-and-agents.md)
- [Configure an experiment](guides/run/configure-an-experiment.md)
- [Choose typed chat or speech](guides/run/choose-typed-chat-or-speech.md)
- [Pair participants with an agent](guides/run/pair-participants-with-an-agent.md)
- [Consent and data-protection documentation](guides/run/consent-and-data-protection.md)
- [Recruit participants through Prolific](guides/run/recruit-through-prolific.md)
- [Pilot an experiment and open intake](guides/run/pilot-and-open-intake.md)
- [Monitor a running experiment](guides/run/monitor-a-running-experiment.md)
- [Update a game during a study](guides/run/update-a-game-during-a-study.md)
- [Upgrade Parlando](guides/run/upgrade-parlando.md)

**Analyze the data**

- [Export and analyze the corpus](guides/data/export-and-analyze-the-corpus.md)
- [Replay and inspect sessions](guides/data/replay-and-inspect-sessions.md)
- [Delete a participant's data](guides/data/delete-a-participants-data.md)
- [Record provenance and archive a study](guides/data/provenance-and-archiving.md)

## Reference

- [Command-line interface](reference/cli.md)
- [Experiment configuration](reference/experiment-configuration.md)
- [Game and agent manifests](reference/manifests.md)
- [Scenario files](reference/scenario-files.md)
- [Agent–agent run files](reference/agent-run-files.md)
- [Corpus export format](reference/export-format.md)
- [Python Game SDK](reference/python-game-sdk.md), [Rust Game SDK](reference/rust-game-sdk.md), [Python agent SDK](reference/python-agent-sdk.md), and [participant client library](reference/participant-client.md)
- [WebAssembly component interface](reference/component-interface.md)
- [Remote agent protocol](reference/remote-agent-protocol.md)
- [Participant client protocol](reference/participant-client-protocol.md) and [audio transport](reference/audio-transport.md)
- [Hosting REST API](reference/hosting-rest-api.md)

Further pages: [Troubleshooting](troubleshooting.md) · [Frequently asked questions](faq.md) · [Glossary](glossary.md) · [Cite Parlando](cite-parlando.md) · [Version upgrade notes](upgrading/README.md) · [Privacy templates](privacy/README.md) · [Developing Parlando itself](development/README.md)
