# Troubleshooting

This page collects problems that commonly occur, with their causes and remedies. Messages are quoted as Parlando prints them.

## Building and testing

**`componentize-py (install version 0.25.1 in the Python environment)`.** `parlando build` could not run `componentize-py` for a Python game. Activate the project's virtual environment, or install the tool in it: `.venv/bin/python -m pip install componentize-py==0.25.1`.

**The Rust build fails with a missing `wasm32-unknown-unknown` target.** Install the target with `rustup target add wasm32-unknown-unknown`.

**`manifest requires a component path or game source`.** `game.yaml` names none of `cargo_manifest`, `python`, and `component`. See [Manifests](reference/manifests.md).

**`scenario … step N: expected …, got …`.** The game's output differs from the scenario file at the given step. The message shows both values. If the change in the game is intended, update the scenario; otherwise, the scenario has found a bug. See [Test a game](guides/build/test-a-game.md).

**`accepted output diverged from the uninterrupted control`.** Two sessions with the same seed and actions produced different results. The game depends on something other than its seed and the actions, such as the system clock, an unseeded random generator, or iteration over an unordered collection. See [Write the game rules](guides/build/write-the-game-rules.md#rules-that-make-sessions-reproducible).

**`game configuration field … looks like a credential; add it under Game secrets instead`.** A field of the game configuration is named like a key or password. Move the value to **Game secrets**.

## Local agents

**`game archive SHA-256 mismatch`** or **`expected game … at …, found …`.** The game package to which the agent is pinned has changed. Rebuild the game if necessary, then run `parlando agent set-game dist/GAME-VERSION.zip` in the agent's project to pin the new package and regenerate the game types. Fix any compiler errors that the regenerated types cause.

## Hosts and deployment

**The root URL shows a progress bar, and every other page answers 503.** The host is upgrading its databases after a new release. Wait until the progress bar has finished. See [Upgrade Parlando](guides/run/upgrade-parlando.md#database-schema-upgrades).

**`database schema version N is newer than version 18 of this Parlando release`** or **`… is older than version 17, the oldest version this Parlando release can upgrade`.** The database was written by a release that this host cannot upgrade from, or by a newer release. Parlando leaves such a database untouched. Run the release that wrote it, or restore the backup from before the upgrade. On a deployment host, only the affected game stays offline.

**A game is marked as unavailable on the Games page after an upgrade.** Its package was built for an earlier release and cannot be loaded. Rebuild it with the current SDK and install it again under the same game ID; then rebuild and reinstall its local agents. See [Upgrade Parlando](guides/run/upgrade-parlando.md#rebuilding-games-and-agents).

**`This game has an experiment open for testing or participant intake.`** A new package cannot be installed while an experiment of the game is testing or active. Stop or pause intake first. See [Update a game during a study](guides/run/update-a-game-during-a-study.md).

**The upload is refused because installed agents cannot run on the new game.** The game's declarations changed in a way that its local agents no longer match. Rebuild the agents with `parlando agent set-game` against the new package, or delete them: the dashboard offers this, and `parlando deploy --delete-incompatible-agents` does it from the command line.

**`Participant connections are still open for this game.`** A participant's browser is still connected to a session of the game. Wait until the session has ended, or end it in the dashboard, and upload again.

**`Sign in to deploy to … Run: parlando login --server …`.** `parlando deploy` has no credential for the host. Run the command shown.

**`Create the first administrator before signing in with the CLI.`** Open the host's dashboard in a browser and create the administrator account.

## Configuring and opening intake

**`This experiment cannot be started yet.`** The configuration is valid, but something needed at run time is missing, such as the Speechmatics or ElevenLabs API key under **Game settings** or the ElevenLabs voice ID. The list below the heading names the missing items.

**`direct participant information version and URL must be configured together`.** Fill in both fields or neither.

**Validate YAML succeeds, but a local preview fails to start.** **Validate YAML** checks only the form of the game configuration. The game's `init` checks its values, for example a permitted range, when a session starts. The session log shows the game's message.

**Participants are turned away although intake is open.** A capacity limit has been reached: active sessions, waiting sessions, participants who have not yet joined, speech-recognition streams, or free disk space. The **Progress** and **Sessions** tabs show the current numbers; see [Experiment configuration](reference/experiment-configuration.md#capacity-capacity) for the limits.

## Remote agents

**`failed to connect to remote agent service`.** Nothing is listening at the configured **Agent endpoint**. Start the agent, and check the port and whether the agent listens on the same address (for example `127.0.0.1` versus `localhost`).

**`cleartext remote-agent endpoints are allowed only on loopback; use https`**, **`non-loopback remote-agent TLS requires PARLANDO_REMOTE_AGENT_TOKEN`**, or **`remote agent host is not listed in PARLANDO_REMOTE_AGENT_ALLOWED_HOSTS`.** An agent on another machine must be reached over https, with a shared token, and with its host name allowed on the Parlando host. See [Pair participants with an agent](guides/run/pair-participants-with-an-agent.md).

**The agent stops acting in the middle of a session.** The session log shows an agent error. The agent reached the **Invalid-action limit** or raised an exception. Parlando then stops calling the agent, but the session continues until the participant leaves or the idle timeout ends it, which leaves the participant waiting. Test the agent with agent–agent runs before piloting.

**The session log shows `PROBLEM Action was sent but no accepted/rejected result was logged` after an agent's action.** In version 0.8.0, this note can appear for an agent action that the game rejected. The rejection itself is recorded correctly, and the agent receives it as `action_rejected`.

## Agent–agent runs

**`unsupported agent experiment schema`.** The run file's `schema` must be `parlando-agent-experiment/v1`.

**`experiment selects game "…", but this runner was compiled for "…"`.** The run file's `game.id` does not match the game package. Pass the right package with `--package`, or run the command in the game's directory.

**Many sessions end as `quiescent` with few actions.** Both agents responded with neither an action nor a message in turn, which ends the session. Usually each agent was waiting for the other, for example a Builder that waits for an instruction and a Director that waits for a question. Run with `trace: decisions` and read the last decisions of such a session. [Control when an agent acts](guides/agents/control-when-an-agent-acts.md) describes the schedules.

**`training learner "…" is not registered as an RL agent`.** Training requires a launcher that registers the learner's factory; `parlando run` alone cannot train. See [Train an agent with reinforcement learning](guides/agents/train-with-reinforcement-learning.md).

## Data

**`Archived experiments must be restored before export`.** Unarchive the experiment, export, and archive it again.

**The export contains fewer sessions than the dashboard.** Sessions from **Local preview** and **Test through Prolific** are excluded from the export.
