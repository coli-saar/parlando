# Frequently asked questions

**Can a game have more than two players?** No. Every Parlando session has exactly two roles, A and B. Each role can be played by a participant or an agent.

**Can both players be agents in a hosted experiment?** No. A hosted experiment pairs two participants, or one participant (role A) with one agent (role B). Agents play each other in [agent–agent runs](guides/agents/evaluate-agents-without-participants.md), which run without a host.

**Can the agent play role A?** Not in a hosted experiment in version 0.8.0: the agent always plays role B. Design the game so that the role the agent should take is role B. In agent–agent runs, either role can be assigned to any agent.

**Does Parlando record audio?** No. In speech experiments, audio is relayed between the participants and, if speech recognition is enabled, streamed to Speechmatics, but it is not stored. The corpus contains the transcripts with word timings. See [Choose typed chat or speech](guides/run/choose-typed-chat-or-speech.md).

**Can I use a speech recognizer other than Speechmatics, or one that runs locally?** Not in version 0.8.0. The server uses a provider-neutral interface internally, so that other recognizers can be added, but Speechmatics is the only one included.

**Can participants see each other's actions?** Only as far as the game's rules allow. A player never receives the partner's action itself; it receives its own view and, if the rules report one, an observation of the change. See [How Parlando works](overview/how-parlando-works.md).

**Can I run several conditions at the same time?** Yes. Create one experiment per condition. Experiments have separate URLs, intake, and exports. Random assignment of participants to conditions is done outside Parlando, for example with separate Prolific studies or a redirect.

**Can I use a language model as a player?** Yes, as a remote agent. See [Use a language model as a player](guides/agents/use-a-language-model-as-a-player.md).

**Do I need to know Rust?** No. Games can be written in Python, remote agents in Python or any language with gRPC, and the participant interface in JavaScript with React. Rust is needed only for local agents and for training launchers.

**Can I change the game during a study?** Yes, between phases of intake. Each session records the game version and configuration revision under which it ran. See [Update a game during a study](guides/run/update-a-game-during-a-study.md).

**Where is the data stored?** In a SQLite database on the host. Parlando does not send study data anywhere except to the speech services that an experiment enables. See [Consent and data-protection documentation](guides/run/consent-and-data-protection.md).

**Can I replay a session?** Yes, in the dashboard, which shows each role's view and the conversation at every point of the session. See [Replay and inspect sessions](guides/data/replay-and-inspect-sessions.md).
