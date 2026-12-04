# Configure an experiment

An **experiment** is one condition of a study as it runs on a host: a game together with a configuration and a participant URL. Each experiment collects its own sessions, has its own intake, and is exported separately. A study with several between-subjects conditions therefore usually consists of several experiments of the same game, for example `pantry-typed` and `pantry-speech`. This guide describes how experiments are created and configured, and how Parlando records their configurations.

## Create an experiment

Open the game's dashboard from **Games** and choose **New experiment**. The experiment ID may contain 1 to 128 ASCII letters, digits, dots, dashes, and underscores. It is part of the participant URL, which has the form `/e/GAME~EXPERIMENT/` on the participant address, for example `https://parlando.example.org/e/pantry~pantry-pilot/`. A new experiment is **inactive**: it accepts no participants until intake is opened.

**Clone** copies the configuration of an inactive experiment to a new experiment ID. It is the simplest way to create a second condition that differs in one setting.

**Notes** is a free-text field for the experimenter's own records.

## Configuration revisions

The configuration can be edited only while the experiment is inactive. Each **Save new revision** stores a new, numbered **configuration revision**; earlier revisions are kept. Every session records the revision under which it ran, and the export reports it as `config_revision`. If the configuration changes between pilot and data collection, the sessions of each phase can therefore be told apart.

When a revision is saved, Parlando validates it. Problems that prevent saving are shown at the field. Problems that only prevent opening intake, such as a missing API key for an enabled speech service, are listed at the top of the form with the heading *This experiment cannot be started yet.*

## Sections of the configuration

The configuration form groups the settings into sections. [Experiment configuration](../../reference/experiment-configuration.md) lists every field with its YAML name and default.

**Progress.** The number of sessions the experiment should collect. The **Progress** tab compares completed sessions with this target. Reaching the target does not close intake.

**Session lifecycle.** The time limits that apply to every session:

| Setting | Default | Meaning |
| --- | --- | --- |
| Waiting-session timeout | 600 s | How long a participant waits for a partner before the session ends as *game did not start* |
| Reconnect grace | 15 s | How long a disconnected participant may return before the session ends for them |
| Idle timeout | 1,800 s | How long a running session may go without an accepted action or message |
| Maximum lifetime | 14,400 s | The absolute limit on a session's duration, including waiting |

The defaults are generous. For a study with a known task duration, it is advisable to set the maximum lifetime to a small multiple of the expected duration and the waiting timeout to what participants were told in the study description.

**Participant access and consent.** Whether participants can enter directly through the experiment's URL, the participant information, and the consent items shown before the game. See [Consent and data-protection documentation](consent-and-data-protection.md).

**Communication.** Typed chat or speech, and the speech settings. See [Choose typed chat or speech](choose-typed-chat-or-speech.md).

**Prolific study and completion paths.** The link to a Prolific study. See [Recruit participants through Prolific](recruit-through-prolific.md).

**Players and agents.** Whether two participants are paired with each other or one participant is paired with an agent, and the agent's settings. See [Pair participants with an agent](pair-participants-with-an-agent.md).

**Capacity.** Limits that protect the host: the number of simultaneously active sessions (30), waiting sessions (60), participants who have entered but not yet joined a session (120), speech-recognition streams (32), and the free disk space below which no new sessions are admitted (256 MB). Participants who arrive when a limit is reached are turned away rather than admitted to a session that might fail.

**Game configuration.** The game's own settings, entered as YAML. **Validate YAML** checks them against the game's declared configuration. For Pantry, `slots: 3`. A game that requires settings cannot start sessions with an empty configuration; [Make a game configurable](../build/make-a-game-configurable.md) describes how games declare settings.

![The Game configuration section with the Pantry setting slots: 3 and the result of Validate YAML.](../../images/screenshots/configuration-game-options.png)

Validation checks the form of the settings. Restrictions that the game checks when a session starts, such as a permitted range, are only detected by starting a session. Start a local preview after every change of the game configuration.

**Game secrets.** Named credentials that a game or a local agent needs, such as an API key. Their values are write-only: they are not shown again, not stored in configuration revisions, and not exported. A game or agent refers to a secret by its name.

## Credentials that belong to the game

API keys for the speech services and for Prolific are not part of an experiment's configuration. They are entered once per game under **Game settings** in the game's dashboard and are used by all of its experiments. **Game settings** also contains the name of the institution, which appears in the consent templates, and the **Administrator IP ranges**.

## What to record

For each experiment in a study, record the experiment ID, the configuration revisions used for data collection, the game's package revision, and, for local agents, the agent's package revision. The export contains the first two and the game version for every session; [Record provenance and archive a study](../data/provenance-and-archiving.md) describes the rest.
