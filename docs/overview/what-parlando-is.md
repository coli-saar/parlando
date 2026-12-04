# What Parlando is

Parlando is a platform for collecting dialogue data from two-player games played in the web browser. It treats a dialogue game as an experimental instrument. The game controls what each player can know and do, the players' conversation is the behavior under study, and the platform records the conversation and the game together so that one can be analyzed in terms of the other. This page describes the kinds of studies that follow from this design and the limits within which Parlando operates.

## Dialogue games as instruments

In a dialogue game, two players share a task, but neither has all the information or all the means needed to complete it alone. One player may see a goal that the other cannot see. One player may be able to act on the world while the other can only describe it. The asymmetry makes communication necessary, and the structure of the game determines what the players must talk about. A researcher who designs the game therefore controls, to a considerable degree, which communicative phenomena appear in the data: reference to objects, instructions and their repair, negotiation, clarification requests, and grounding.

Parlando records both channels of the interaction. Every accepted game action, every message, and every spoken utterance is stored with its time and its author, together with what each player could see at that moment. This makes it possible to ask questions that a transcript alone cannot answer, such as whether a listener who asked for clarification then acted correctly, or how long a speaker waited after a partner's move before describing the next step.

## Kinds of studies

Each of the two roles in a game can be played by a human participant or by a software agent. This yields three kinds of sessions, all of which run the same game rules.

**Human–human sessions** produce a dialogue corpus. Participants enter through a link or through [Prolific](https://www.prolific.com/), give consent, wait for a partner, and play. Each experiment uses either typed chat or live speech. In a speech condition, Parlando streams audio between the two browsers, sends it to a transcription service, and stores the final transcripts with word timings. It never stores the audio itself.

**Human–agent sessions** pair a participant with an agent. The agent receives exactly what a human in its role would see, and it communicates through the same channel. In a speech condition, Parlando transcribes the participant for the agent and synthesizes the agent's replies as audio. This supports evaluating a dialogue system with people, or using an agent as a controlled confederate.

**Agent–agent sessions** run without a browser. They are executed in batches from the command line and are intended for evaluating agents against each other and for training them with reinforcement learning. Because the game rules and the information boundary are the same as in live play, a policy trained in agent–agent sessions can afterwards be placed into a human–agent experiment without changes.

## What Parlando provides and what you provide

A Parlando game has two parts that you write. The **rules** define the state of the game, the actions each player can take, and what each player sees. They are written in Python or Rust and compiled to a WebAssembly component. The **participant interface** is a JavaScript application, usually written with React, that displays a player's view and sends that player's actions. The [tutorial](../tutorial/README.md) builds both parts for a small game.

Parlando provides everything around the game that an experiment needs. This includes the participant entry page, consent collection, pairing participants in a waiting room, the chat or speech channel, timeouts and reconnection, the return of participants to Prolific with the correct completion code, an administrator dashboard for monitoring and replaying sessions, pseudonymous corpus export, and a generated record of how the experiment processes personal data. Agents can be written in Rust, in which case they run inside the Parlando server, or in Python, in which case they run as a separate process that the server contacts over the network.

## Design commitments

Several properties of Parlando follow from its purpose as a research instrument, and they recur throughout this documentation.

**The server holds the only authoritative game state.** Browsers and agents propose actions; the game rules running on the server accept or reject them. A participant cannot change the game by manipulating the browser.

**Each player receives only its own view.** The game decides what each role may see. A player never receives the other player's actions directly, only what the game chooses to reveal about them. Agents are subject to the same boundary as people.

**Sessions are reproducible.** A session is fully determined by its configuration, its random seed, and the sequence of accepted actions. Parlando can therefore replay any recorded session in the dashboard exactly as each player saw it.

**Every session is tied to what produced it.** Each session records the game version, the exact package revision, and the configuration revision under which it ran. See [Record provenance and archive a study](../guides/data/provenance-and-archiving.md).

**Parlando retains as little personal data as the experiment requires.** Audio is processed live and discarded. Exports identify participants and dialogues by pseudonymous labels. Participants who decline consent are not stored. See [Consent and data-protection documentation](../guides/run/consent-and-data-protection.md).

## Limits

Parlando is deliberately narrow, and the following limits are worth knowing before you commit to it.

- A game has exactly two roles, called A and B. Games with three or more players are not supported.
- Participants play in a web browser. Speech requires a microphone and, outside your own computer, an HTTPS address.
- In a human–agent experiment, the agent always plays role B.
- Recruitment is built in for direct links and for Prolific. Other platforms can send participants to a direct link, but Parlando does not report completion back to them.
- Transcription uses Speechmatics, and speech synthesis for agents uses ElevenLabs. Both require accounts with those providers.
- A host serves one current package per game. When you replace a game, new sessions use the new package. Earlier sessions keep the record of the version they ran.
- Parlando does not compute payments, bonuses, or exclusion decisions. It records the facts from which you make them.

## Next steps

- [How Parlando works](how-parlando-works.md) introduces the concepts used in the rest of the documentation.
- [Getting started](../getting-started.md) runs a game on your computer within a few minutes.
