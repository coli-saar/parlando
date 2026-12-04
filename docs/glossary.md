# Glossary

**Action.** A move in the game, submitted by a player and accepted or rejected by the game's rules. Accepted actions change the state and are exported; rejected actions are recorded only in the session log. See [How Parlando works](overview/how-parlando-works.md).

**Activation issue.** A missing credential or setting, such as an API key for an enabled speech service, that does not prevent saving a configuration revision but prevents opening intake.

**Agent.** A software player. A *local agent* is compiled to WebAssembly and installed on the host; a *remote agent* is a separate program that the host calls over gRPC. See [Write an agent](guides/agents/write-an-agent.md).

**Agent–agent run.** A set of sessions in which two agents play each other without participants, executed by `parlando run` from a [run file](reference/agent-run-files.md).

**Checkpoint.** (1) A snapshot of a game's state that the game may return so that the host can restore a session without replaying it. (2) In reinforcement learning, an identifier of a trained model that the learner returns after an update.

**Completion.** The record that the game returns when it ends, for example the score. It is shown on the final screen, delivered to agents, and exported with the session.

**Component.** The compiled game (`game.wasm`) or local agent (`agent.wasm`): a WebAssembly component that implements Parlando's [component interface](reference/component-interface.md).

**Configuration revision.** A numbered, stored version of an experiment's configuration. Every session records the revision under which it ran.

**Corpus export.** The file in format `parlando.corpus.v1` that contains an experiment's sessions, events, and completions. See [Export format](reference/export-format.md).

**Delivery.** What an agent receives between two decisions: a transition its role perceived, a message from its partner, or both.

**Experiment.** One condition of a study on a host: a game with a configuration, a participant URL `/e/GAME~EXPERIMENT/`, its own intake, and its own sessions.

**Factory.** The component of a host that creates agents of one kind, identified by a factory ID: `remote_grpc` for remote agents, or the ID of a local agent.

**Game ID.** The identifier of a game, for example `pantry`. It appears in the participant URL and cannot change once the game is installed.

**Game secret.** A named credential that a game or agent reads at run time. Game secrets are write-only and are never stored in revisions or exports.

**Host.** A running Parlando server (`parlando serve`) with its dashboard, its installed games, and its database.

**Intake.** Admission of participants to an experiment. An experiment's intake state is *inactive*, *testing*, *active*, *completed*, or *archived*. See [Pilot an experiment and open intake](guides/run/pilot-and-open-intake.md).

**Learner.** The part of a reinforcement-learning setup that trains a model from trajectory steps and returns checkpoints.

**Local preview.** A testing mode in which the experimenter plays both roles in two browser tabs. Its sessions are excluded from the export.

**Manifest.** `game.yaml` or `agent.yaml`: the file that identifies a game or agent project and says how to build it. See [Manifests](reference/manifests.md).

**Message.** Something one player says to the other: typed text, a transcribed spoken utterance, or an agent's message.

**Observation.** What one role perceives of an accepted action, as determined by the game's rules. An observation describes a change; a view describes the current state.

**Package.** The built archive of a game (`ID-VERSION.zip`) or local agent (`agent-ID-VERSION.zip`) that is installed on a host.

**Package revision.** The SHA-256 hash of a package's content, which identifies exactly which build a host is running.

**Participant ID.** The pseudonymous three-word identifier of a participant in the dashboard and the export, for example `tenderly-cedar-meerkat`.

**Role.** One of the two seats in a game, `A` or `B`. Roles usually have different views and abilities.

**Scenario.** (1) In a [scenario file](reference/scenario-files.md), a scripted session with expected views, used by `parlando test`. (2) In a [run file](reference/agent-run-files.md), a game configuration with a list of seeds.

**Schedule.** In an agent–agent run, the rule that determines which agent is asked to decide next.

**Seed.** The number from which a session's random choices are derived. The same game, configuration, seed, and actions always produce the same session.

**Session.** One play of a game by two players, from the waiting room to the end, identified by a three-word session ID such as `softly-autumn-mesa`.

**Session log.** The dashboard's chronological record of a session, including rejected actions and agent errors.

**Transition metadata.** Data that the game's rules return with an accepted action for analysis, exported with the action event.

**View.** What one role can see of the current state, as determined by the game's rules.

**Wakeup.** A timer that an agent requests so that it is asked to decide again after a delay, even if nothing has happened.
