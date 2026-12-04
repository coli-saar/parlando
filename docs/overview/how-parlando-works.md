# How Parlando works

This page introduces the concepts on which the rest of the documentation relies. It first describes how Parlando organizes games, experiments, and sessions. It then explains what happens during a single turn of play, and finally how communication, agents, and reproducibility fit into this model.

## Games, experiments, and sessions

![Parlando's domain model. A host serves games. Each game has package revisions and experiments, each experiment has configuration revisions and sessions, and each session has two roles.](../images/diagrams/domain-model.svg)

A **host** is a running Parlando server. It stores its data in a single directory, the **store**, and serves both the administrator dashboard and the pages that participants open. One host can serve many games and many experiments at the same time.

A **game** is identified by a short ID such as `pantry`. You build a game into a **package**, a ZIP file that contains the compiled rules, the participant interface, and a manifest. When you upload a package, the host computes a **package revision**, a content hash of every file in the ZIP. The revision identifies the exact build that participants used, including changes to the interface that leave the rules untouched.

An **experiment** is one study condition for one game. It has an ID that is unique within its game, such as `pantry-pilot`, and a participant URL of the form `/e/pantry~pantry-pilot/`. Its settings include the communication mode, the partner (human or agent), consent statements, timeouts, Prolific recruitment, and game-specific options. Each time you save changed settings, Parlando creates a new **configuration revision**. Settings can only be changed while the experiment is not admitting participants, so every session runs under a single, recorded revision.

A **session** is one play-through of the game by two players. The players occupy the two **roles** of the game, called A and B. A role is the game's notion of a player position. For example, in the tutorial game role A is the Director and role B is the Builder. A **participant** is a person who has entered an experiment. Parlando assigns each participant to a role when a session forms.

An experiment's **intake** determines whether it admits participants. An inactive experiment admits nobody. During **testing**, it admits participants through a local preview, and the resulting sessions are kept out of the research export. When **active**, it admits research participants. See [Pilot an experiment and open intake](../guides/run/pilot-and-open-intake.md).

## State, views, and observations

![One turn in Parlando. The Builder's action goes to the game rules on the server. The rules update the state and return a new view to each player and an observation to the Director. The action itself never reaches the Director.](../images/diagrams/one-turn.svg)

The game rules run on the server and hold the **state** of each session, which is the complete situation of the game. No player sees the state directly. Instead, the rules compute a **view** for each role, which is the part of the state that the role is entitled to know. In the tutorial game, the Director's view contains the target arrangement of the shelf, and the Builder's view contains the shelf as it currently is. The two views are disjoint, which is what forces the players to talk.

A player changes the game by submitting an **action**. The rules check whether the action is legal. If it is not, they reject it with a short rejection code and leave the state unchanged. If it is legal, they update the state and return what each role noticed of the change. This is the role's **observation**. An observation can be empty, and the two roles can observe different things. In the tutorial game, when the Builder moves an item, the Director observes which slot changed but not which item was placed there. After every accepted action, each role receives its new view and its observation, if any.

The action itself is never shown to the other player. A player learns about a partner's move only through the observation and the changed view that the rules provide. This gives the game designer precise control over what each player perceives, and it is the boundary to which agents are also held.

When the game reaches its end, the rules report a **completion**, a value shared by both roles that records the outcome. Parlando then ends the session and shows each participant the result.

## Actions and messages

Parlando distinguishes between acting and communicating. **Actions** change the game state and go through the rules. **Messages** are what players say or type to each other. They never change the state, and the rules never see them. Parlando delivers messages directly to the partner and records them in the session.

Each experiment uses one of two communication modes. In **typed chat**, players exchange text messages in a panel next to the game. In **speech**, players talk through their microphones. Parlando relays the audio between the browsers in real time. If transcription is enabled, it sends the audio to a speech recognition service and stores the final transcript of each utterance, with word timings where the service provides them. The audio itself is not stored. The same game package works in both modes. See [Choose typed chat or speech](../guides/run/choose-typed-chat-or-speech.md).

## Agents

An **agent** is a program that plays one role. It receives the same views, observations, messages, and completion that a human in its role would receive, and it can submit actions and send messages. It never receives the state or the partner's actions. In speech experiments, the agent receives the transcripts of its partner's utterances, and Parlando synthesizes the agent's messages as audio.

![The three kinds of sessions. Human–human sessions connect two browsers through the server. In human–agent sessions, an agent takes one role. In agent–agent sessions, two agents play without browsers.](../images/diagrams/session-kinds.png)

Agents come in two forms. A **local agent** is written in Rust, compiled to WebAssembly, and uploaded to the host like a game. It runs inside the server, which makes it fast and deterministic. A **remote agent** is a separate program, typically written in Python, that the server contacts over the network. Remote agents can use GPUs, large language models, or any library. See [Write an agent](../guides/agents/write-an-agent.md).

## Packages and the host

The compiled rules are a WebAssembly component. WebAssembly is a portable binary format that the server executes in a sandbox. Each session gets its own instance of the component, so sessions cannot interfere with each other, and a fault in one session does not affect the others. Because the rules are compiled to a common format, they can be written in any language with a WebAssembly toolchain. Parlando provides software development kits (SDKs) for Python and Rust that hide the details of the component interface.

The participant interface is an ordinary web application. Parlando's JavaScript client library supplies a `ParticipantApp` component that handles entry, consent, the waiting room, the communication panel, reconnection, and the end screen. Your code renders only the game itself. See [Build the participant interface](../guides/build/build-the-participant-interface.md).

![What a game package contains. The manifest describes the game, the WebAssembly component runs on the host, and the browser application runs in each participant's browser.](../images/diagrams/package-anatomy.svg)

## Determinism and replay

The rules receive a random **seed** when a session starts and must draw all randomness from it. Given the same configuration, seed, and sequence of accepted actions, the rules then produce the same states, views, and observations. Parlando relies on this property in two ways. It rebuilds a session's state from its recorded actions when a game instance has to be recreated, and it lets you **replay** any recorded session in the dashboard, frame by frame, from either player's perspective. See [Replay and inspect sessions](../guides/data/replay-and-inspect-sessions.md).

## Next steps

- [Getting started](../getting-started.md) puts these concepts into practice with a small game.
- [What the data looks like](what-the-data-looks-like.md) shows how a recorded session appears in an export.
