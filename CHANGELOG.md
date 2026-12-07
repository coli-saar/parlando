# Changelog

All notable changes to Parlando releases are tracked in this file.

The format is based on Keep a Changelog, and this project uses semantic versioning for the coordinated Rust, JavaScript, and Python packages.

## Unreleased

## [0.8.0] - 2026-12-07

For upgrade instructions, see the [migration guide](docs/upgrading/0.7-to-0.8.md). Games, agents and browser clients must be ported and rebuilt.

### Changed

- Python dependency names change from `parlando-python-sdk` to `parlando-game-sdk` and from `parlando-agent-sdk` to `parlando-remote-agent`. Existing Python imports continue to work.
- **Breaking:** Participants and agents no longer receive submitted actions. A game reports what each role perceives of an accepted transition as an *observation* (`Game::step` returns `Observed`; the Rust `Game` trait gains `ObservationA` and `ObservationB`, and Python's `Game` takes eight type arguments). The actor is always notified of its accepted action; the other role is notified only when it has an observation or its view changed. Browser snapshots expose `view` and `transition.observation` instead of `observation`, `actor` and `action`, `act()` returns a promise of the outcome, and stored results rename `final_observation` to `final_view`. The game WIT world is still `parlando:game@5.0.0` and the agent world is now `parlando:agent@2.0.0`; the participant protocol is version 3 and the remote-agent gRPC service is `parlando_agent_v6`. Rust agents declare `type Observation` and receive `Delivery` values whose `Transition` carries `own_action`; Python remote agents receive `NO_OBSERVATION` when the game reported none. Games, agents and clients built with 0.7.0 must be rebuilt.
- **Database schema 19:** The SQLite schema version is now 19. Parlando upgrades older databases automatically at startup, for the standalone server's database and every game's research database on a deployment host. It writes a backup beside each database first, applies each step in its own transaction, then verifies integrity. While the upgrade runs, `/` shows a progress bar, `/health` succeeds, and every other route, including sign-in, answers `503`. A game whose database cannot be upgraded stays offline while other games start. Step 18 renames `final_observation` to `final_view` in stored participant results; no information is lost. Step 19 removes the agent action timeout from stored experiment configurations; the removed value has no replacement and remains in the backup.
- A deployment host no longer exits when a stored game cannot be loaded, for example because it was built for an older game ABI. The game is disabled with its error on the dashboard, requests for it answer `503`, and uploading a new build of the same game ID replaces it.
- Selecting Speech in the dashboard enables speech recognition and warns while it is off.
- The host no longer caps package size, entry count or manifest size, no longer times out a slow package upload, no longer restricts concurrent uploads, no longer caps the size of a message on the participant game socket, no longer limits a game instance's memory, tables or core Wasm instances, and no longer times out agent shutdown after five seconds. Agent callbacks have no time limit either: the experiment setting `agents.human_vs_agent.act_timeout_seconds`, the dashboard's **Action timeout** field, the gRPC deadline, and the agent–agent run keys `limits.callback_timeout_seconds`, `limits.shutdown_timeout_seconds` and `limits.session_timeout_seconds` (and the `deadline` session outcome) are removed, and a configuration that still contains them is rejected. The per-call fuel budget remains. In headless runs, reaching the rejected-action limit now counts as an ordinary outcome, so it no longer stops a training run, and it marks the learner's last step `terminal`. The component wire format no longer limits payload size, node count or schema size in the Rust and Python game SDKs; only the nesting depth of 64 containers remains.
- The Rust function `deployment::deploy` takes a new `delete_incompatible_agents` argument.

### Added

- A game's browser code can write to the session's research log at any time during play with `snapshot.log(text)`. Entries are stored privately with `source: "client"` and the sender's role, appear in exports and in the dashboard as "Client log", and have no size or count limit. A host must run this release before it serves a game that uses it. See [Research log entries from the browser](docs/reference/participant-client-protocol.md#research-log-entries-from-the-browser).
- A game component can write to the session's research log from any `Game` method with `parlando_game_sdk::log(text)` in Rust or `parlando_game_sdk.log(text)` in Python. Entries are stored with `source: "game"`, are fire and forget and have no size or count limit; the host discards log calls made while it replays actions to rebuild a lost instance, so a turn is not logged twice. The WIT world `parlando:game@5.0.0` gains the optional `parlando:game/logging` import; Rust games that never log import nothing new; every Python game and every game that logs needs a host running this release. See [Writing to the session log](docs/reference/component-interface.md#writing-to-the-session-log).
- Deployment hosts can delete games and agents: **Delete** buttons in the dashboard, `parlando delete game|agent`, and `DELETE /api/hosting/packages/{game}[/agents/{agent}]`. Research data survives a game deletion unless `--data` (`?data=true`) is given.
- When a game upload fails because installed agents cannot run on it, the host answers `409 Conflict` with the list of those agents. The dashboard offers to delete them and deploy; `parlando deploy` asks in an interactive terminal or accepts `--delete-incompatible-agents`.

### Fixed

- A deployment no longer fails with "This game still has unfinished participant sessions". Unfinished sessions that nobody is connected to (abandoned test sessions, sessions of a stopped preview) are ended as technical failures with the recorded reason `game_replaced` right before the new game or agent revision is installed, and stay in the research record. A game with an experiment open for testing or intake, or with participants still connected, is still refused.
- A deployment host that is stopped now releases its port and store lock immediately.

## [0.7.0] - 2026-11-23

For upgrade instructions, see the [migration guide](docs/upgrading/0.6-to-0.7.md).

### Added

- Author stateful component games with the Rust SDK and `parlando new`. Build,
  test, and serve the same package locally or upload it to a persistent Parlando
  host. Each deployed game has a dashboard and research database.

- Scaffold Python games alongside Rust games and run their scenarios and packages with the same CLI. The shared host supports named experimenter accounts, browser-authorized CLI uploads, and a dashboard at the root of the administrator origin. Trusted deployments can share one origin with participants.
- Build and deploy Rust Wasm policies as separate agent ZIPs. `parlando agent new` generates Rust types from a pinned game ZIP, including games written in Python. Use `parlando agent set-game` to select a new archive and refresh the bindings.
- Researchers can search an experiment’s sessions by Prolific participant ID suffix, page through session timelines, and download a corpus from a consistent database snapshot.
- For trusted agent–agent workloads, `execution.wasm_metering: none` disables fuel accounting. The default remains `fuel`.
- The React client includes a styled `CommunicationWidget`. Games can use its default placement or put it inside their own layout. The same widget displays typed chat or microphone controls according to the experiment mode.
- The runtime stress harness supports typed human–human and human–agent games. The prerelease suite exercises both communication modes and verifies two-way typed chat in the packaged Rust and Python starters.

### Changed

- Experiments select `communication.mode: typed` (default) or `speech`. The game dashboard groups and disables speech settings in Typed mode, retaining their values. Typed experiments use no audio transport or speech providers. Speech experiments reject human-authored typed messages.
- Schema 17 stores the communication mode in each experiment revision. Replay reads the mode recorded for the session. Upgrade populated schema-16 databases offline and rebuild participant assets with the matching client.

- Live play, replay and headless experiments now execute Wasm games. Custom Rust hosts load components with `LoadedGame`. The game-authoring trait lives in `parlando-game-sdk`.

- Rename the Rust SDK crate from `parlando-component-sdk` to `parlando-game-sdk`.
  Update Rust imports to `parlando_game_sdk` and replace `ComponentWire` and
  `ComponentDecode` derives with one `GameValue` derive. The SDK rename preserves compatibility for components already built for the v4 world.
- Build and upload games as a single `dist/<game-id>-<game-version>.zip` file. Both the CLI
  and the dashboard accept the same ZIP, including its manifest, Wasm component
  and optional participant assets.
- Start the local or shared host with `parlando serve --store DIRECTORY`. Use
  `parlando deploy` to install or replace a game package. Manage
  experiment creation, intake, replay, and export in the game dashboard. The
  host mounts the game immediately. Each experiment controls its own intake. A
  replacement preserves study records and installed agents, and the host checks
  agent compatibility before accepting the new game. The CLI prints readable results by default and supports `--json` for scripts.
- Component games use the v4 WIT world. The host reads the guest's schema once
  at load time. Configuration, actions, observations, completion and metadata
  cross the game boundary as MessagePack values. Build guests with the v4
  bindings and retain matching host and guest builds for historical replay. Local Rust policies
  receive `ComponentValue` handles and training batches carry game types.
  The component encoding applies at the guest boundary. The experiment and replay
  configuration changes are described above.
- Configure Rust `RewardFunction` implementations once per run via `configure`.
  Accepted turns use the configured reward without passing YAML parameters again.

### Fixed

- Speech pilots show the microphone level during entry and matchmaking. A participant who reloads while waiting can prepare the microphone again. When transcription is required for startup, play waits for the recognizer to acknowledge readiness.
- Participant recruitment instructions follow the admitted seat. Direct entrants see neutral exit text and Prolific entrants receive their own return handoff.
- Remote gRPC agents receive the remaining callback time allowed by the runtime, including longer deadlines configured for headless experiments.

## [0.6.0] - 2026-11-20

### Added

- Replay newly recorded sessions from the administrator dashboard. Play, pause, seek, and switch
  between player viewpoints in the same game view used for live play.
- Add The Last Screening and Counterweight Hotel as example games for two people or one person
  with a software partner.

### Changed

- Replace the React renderer's `GameSession` with `GameSnapshot` and rename `sendAction` to `act`.
  The shared participant app now renders conversation, microphone, connection, and leave controls.
- Require Rust `Game::State` to implement `Deserialize`. Replay uses the original game rules and
  three game-defined compatibility versions for state, actions, and rules.
- Store one initial state and a sequence of accepted actions. New corpus action events carry
  `null` in their `state` field. Existing records remain available with SQLite schema version 16.
- Update the participant lobby, waiting room, and administrator screens with shared Parlando branding.

### Fixed

- Keep participant admission, action delivery, and session expiry consistent under concurrent
  requests. Preserve active rooms and their settings when intake closes or configuration changes.
- Discard stale reconnect and dashboard responses when their session or experiment changes.
- Export a consistent SQLite snapshot and retain setup logs in session history while omitting
  events before gameplay from the corpus.



## [0.5.0] - 2026-10-05

### Added

- Record word and punctuation timings for recognized human speech and generated agent speech,
  preserving formatted utterance text and nesting tokens under messages in corpus exports.
- Test both production speech adapters against independent game-clock observations, including
  capture gaps, delayed recognition, split generated words, and cumulative synthesis timestamps.

### Changed

- Use one chronological dashboard layout for utterances, tokens, actions, and logs, with
  color-coded actors, aligned speaker bubbles, compact actions, and fixed log controls.
- Show speech-resolution controls only for sessions with recorded speech. Preserve older speech
  without token boundaries rather than inventing timings.
- Make agent and transcription readiness follow usable provider state before activating a game.
- Reject incompatible populated databases explicitly instead of interpreting older schemas at
  startup. The current SQLite schema remains version 16, as in 0.4.3.

### Fixed

- Preserve capture pauses and dropped-frame gaps when mapping ASR sample timestamps to game time.
- Interpret ElevenLabs character offsets once across synthesis chunks and record agent timing
  only after successful audio publication.
- Retain all game events and both speakers in token view, with identical visibility filters.
- Keep complete output from every E2E layer when a release gate fails.


## [0.4.3] - 2026-09-29

### Added

- Added an experiment Progress view with an outcome chart, a real-time chronological session log,
  direct-recruitment targets, and Prolific-derived planned-session targets that can be refreshed
  automatically or manually.
- Added a real-browser release acceptance matrix that drives two independent Chromium clients
  through the participant state machine, alongside the existing process-boundary Prolific matrix
  and a combined human-readable report.

### Changed

- Made the shared participant client explain waiting outcomes with a countdown and Prolific-specific
  partial-payment guidance, without requiring game-specific UI code.
- Kept voice open for a configurable, server-enforced farewell period after an ordinarily completed
  human–human game, with a shared countdown and an immediate end-voice-chat action.
- Documented one coordinated Rust and JavaScript release process with patch-version defaults,
  complete correctness gates, centralized release notes, conditional migration guides, and
  patient handling of npm's browser-based login and publication approval.

### Fixed

- Reused the same Parlando participant and session for a returning Prolific submission while
  allowing the same Prolific participant to enter a new session through a new submission.
- Kept unsuccessful waits as ended sessions with precise causes, consistent dashboard colors, and
  stable progress updates that no longer flicker while polling.

## [0.4.2] - 2026-09-24

### Fixed

- Made the server the authority for each experiment's Prolific setup URL and require the provider
  study to retain that exact route and placeholder template.
- Prevented administrator aliases, malformed public origins, remote HTTP deployments, and literal
  placeholder launch links from producing unusable Prolific participant URLs.

## [0.4.1] - 2026-09-23

### Fixed

- Fixed Prolific study validation to accept the experiment-specific participant URL generated by
  the dashboard (`/e/<experiment-id>/`) instead of requiring the nonexistent `/participant` path.

## [0.4.0] - 2026-08-31

### Added

- Added a process-owned `GameFactory` that constructs one session-owned `Game` with a
  `GameSessionContext`, and added session-scoped logging for games and agents.
- Added repeated remote-agent `session_logs` responses and injected logging through the Python SDK
  context.
- Added headless session execution and experiment support for repeatable agent-agent and learning
  workflows.

### Changed

- Renamed participant-facing room concepts to sessions across HTTP, WebSocket, TypeScript, Rust,
  and SQLite interfaces, including `public_session_id`, `JoinedSession`, and `sessionId`.
- Renamed `session.waiting_room_timeout_seconds` to
  `session.waiting_session_timeout_seconds` and normalized arbitrary session text under the `log`
  event type.
- Simplified the dashboard-configured remote agent to an endpoint and optional YAML mapping. Remote
  protocol v5 removes editable name/version/protocol fields and agent-secret delivery; transport
  authentication is read from `PARLANDO_REMOTE_AGENT_TOKEN` by both processes.

### Removed

- Removed `Game::create_session` and `Game::validate_config`; construction and configuration
  validation now belong to `GameFactory` without compatibility aliases.
- Removed the `/api/rooms` participant surface and the `room_id`, `JoinedRoom`, and `roomId` public
  names without compatibility aliases.

## [0.3.0] - 2026-08-16

Version 0.3.0 introduces a number of major changes:

- The public API was greatly simplified and classes and methods renamed. This is a breaking change that requires migration of existing code.
- Clarified the ontology of experimentation: one Parlando server runs one game (e.g. the Space Game); many experiments can be configured for one game (e.g. human-human vs. human-agent, voice vs. typed); and many sessions can be collected for one experiment. This ontology is used consistently throughout the codebase.
- The admin dashboard is the central way in which an experimenter interacts with a Parlando game. It was greatly improved in functionality and looks.
- Security and privacy were greatly improved.


### Added

- Added application-owned administrator authentication, roles, CSRF protection, participant bearer credentials, one-use game/audio upgrade tickets, exact origin enforcement, bounded resources, transactional action persistence, secret-redaction tooling, hardened container packaging, and authenticated TLS-capable remote agents.
- Added a game-scoped experiment catalogue to each compiled game server, with dashboard creation and cloning, pin/obsolete metadata, immutable configuration revisions, shared institution settings, and isolated participant runtimes at `/e/{experiment_id}`.
- Added Privacy Contract version 1 with four persistence switches, versioned participant-information evidence, fixed `research`, `corpus`, and `full` exports, an authenticated installation-wide privacy status, and counted manual participant deletion in the admin dashboard.
- Added exact semantic game-version binding for experiments and sessions. Historical experiments stay visible, while cloning creates a new experiment for the currently compiled game version.
- Added task-oriented and API-reference migration guides for porting existing 0.2 games and automated migration agents to 0.3 without compatibility aliases.
- Added random three-word identifiers for human participants and dialogues. Human participant identifiers are scoped to one experiment and remain consistent across that experiment's sessions and repeated exports; dialogue identifiers remain consistent across repeated exports. Agent participants instead use descriptive identifiers containing their agent type, implementation name when available, and version.
- Added a deterministic cross-language mute contract that connects the built JavaScript audio sink to the production Rust WebSocket and verifies partner relay, transcription suppression, continued playback, and unmute recovery.

### Changed

- Renamed the published Rust package from `parlando-server` to `parlando` and bumped both `parlando` and `@coli-saar/parlando-client` to 0.3.0. Game crates now import the Rust API through `parlando::...`.
- Replaced the public Rust and JavaScript authoring APIs with narrow game, server, agent, participant-client, and React session boundaries. Games now exchange typed actions, role-specific observations, and shared completion values without exposing authoritative state, generic presentation events, runtime configuration, storage, or protocol internals.
- Made each server process own one compiled game implementation and any number of experiments for that exact game version. Startup resets every experiment to `inactive`; the authenticated dashboard explicitly activates or deactivates each intake, and deactivation leaves existing sessions connected.
- Moved experiment configuration into database-backed dashboard editing. Listener port, database location, and client bundle remain process bootstrap settings. Provider credentials use the explicit game secret store, while exact Speechmatics and ElevenLabs destinations are immutable experiment settings.
- Made all room assignment server-owned and made JavaScript participant authentication implicit in each client instance rather than passing session identifiers through authenticated method signatures.
- Made configuration strict and fail-closed: unknown fields and missing environment placeholders now fail startup, runtime limits and provider URLs are validated, consent copy is plain text, and obsolete no-op switches are no longer accepted.
- Made participant intake capacity-safe with per-peer and global creation limits, pre-insert capacity checks, and cleanup tied to credential expiry.
- Scoped external recruitment identities to one experiment, so the same external identifier receives an independently generated participant identifier in every experiment.
- Changed the `corpus` export description to a publication-oriented `corpus_candidate`: it removes internal identifiers and absolute timestamps but requires removal of recruitment mappings and content review before it can be treated as anonymous.
- Removed participant-entered display names from the browser flow, protocol, runtime, database, admin interface, and exports.
- Replaced the ambiguous client `toggleVoice` operation with explicit reconnect-safe microphone muting. Muting now gates PCM and the cloned transport track while retaining playback and a live, colorless local level meter with an explicit participant-facing state label.
- Simplified the JavaScript startup gate to show only the compiled game name and current platform tasks; removed arbitrary startup-label, eyebrow, setup-copy, and game-hint customization.
- Added an optional game-level operating institution shown above the game title, and derived consent display and enforcement solely from configured consent items instead of a separate `require_consent` flag.
- Versioned SQLite compatibility migrations and narrowed the published Rust and JavaScript package contents and public surface.
- Removed conditional test authentication and the final participant-ID WebSocket compatibility path; unit tests now use real administrator sessions, bearer credentials, CSRF tokens, and one-use game tickets.
- Split router construction, lifecycle policy, dashboard markup, application tests, and storage tests into focused source files.

### Removed

- Removed participant-session identifiers as authentication material and removed credentials, recruitment identifiers, consent evidence, and full configuration from normal research/corpus exports.
- Removed public room-code joining, caller-selected room modes, the test-only memory persistence backend, duplicate voice UI implementations, unused agent selector aliases, and the Space Game's unexposed direct-move and reset actions.
- Removed the `agents.available` configuration and the `/admin/games`, `/api/admin/games`, and `/api/direct/start` compatibility aliases.

## [0.2.0] - 2026-08-13

### Changed

- Added an authenticated Parlando PCM audio relay and server-side transcription provider boundary.
- Routed final speech utterances through the normal conversation and agent-observation path, with duplicate-final protection.
- Routed agent TTS through the same room relay and kept provider credentials out of browser code.
- Stabilized synthesized speech with absolute server frame deadlines, jitter prebuffering, linear browser resampling, short underrun recovery, and underrun diagnostics.
- Made playback worklets self-contained for consumer bundlers and prevented waiting-room transport failures from reacquiring an already prepared microphone.
- Added credential-free provider-contract, token, reconnect, and multi-room tests plus a standalone ten-minute Ratatui stress dashboard with CLI-selectable realistic, saturation, and impaired relay workloads.

## [0.1.3]

### Added

- Added generated-game guidance for explicit terminal outcomes, agent message observation, SDK voice-status widgets, and reliable microphone meter styling.

### Changed

- Improved the default human-human startup flow by keeping room pairing server-owned instead of exposing generic room selection in the shared startup gate.
- Treat browser tab/window teardown like the in-game leave action so room presence updates when participants close the game.
- Made agent action/message responses apply game actions before speech, and made follow-up decisions wait for the next delivered observation.
- Preserved complete playback of longer synthesized agent messages.
- Updated researcher-facing documentation around workflows, build requirements, route names, analysis summaries, and deployment boundaries.

## [0.1.2]

### Changed

- Reworked the agent API toward an event-driven observation and decision model.
- Updated the remote agent protocol and Python SDK surfaces to match the new agent API.

## [0.1.1]

### Added

- Added `ParlandoStartupGate` to `@coli-saar/parlando-client/react` so generated games can reuse one setup, consent, voice-preflight, room-backed waiting-room, WebSocket, and audio-session startup flow.
- Added startup-flow tests for the JavaScript client package.
- Added public config metadata that tells browser clients whether the study is human-vs-human or human-vs-agent.
- Added room presence snapshots to room responses so clients can render readiness for Player A, Player B or an agent, and voice/transcription services.

### Changed

- Moved the game setup sequence from generated/demo game clients into the shared JavaScript client SDK.
- Simplified the Space Game browser client so it renders the active game through `ParlandoStartupGate` instead of carrying its own lobby, consent, matchmaking, WebSocket, and voice startup code.
- Changed human-vs-agent room creation so the server supplies the agent as role B immediately, then keeps the room in the waiting phase until readiness gates pass.
- Updated game-generation guidance to require the SDK startup gate and a room-backed waiting room instead of custom no-room matchmaking flows.
- Bumped `parlando-server` and `@coli-saar/parlando-client` from `0.1.0` to `0.1.1`.

### Removed

- Removed the public no-room matchmaking endpoints and client helpers from the main startup flow.
- Removed generated-client guidance that reimplemented room startup, waiting-room polling, and voice setup locally in each game.

## [0.1.0]

### Added

- First packaged Parlando baseline with `parlando-server` as the reusable Rust experiment server runtime.
- Published the reusable browser SDK as `@coli-saar/parlando-client`.
- Included typed game adapter boundaries, room creation and join flows, WebSocket game updates, conversation events, consent handling, and durable experiment/session export support.
- Included browser audio-session support, transcription, server-side TTS, and agent audio publishing foundations.
- Included local development and generation support through the Space Game demo, documentation, Makefiles, and the `generate-parlando-game` skill.
