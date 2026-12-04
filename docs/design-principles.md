# Parlando design principles

**Status:** Authoritative. New APIs, protocols, games, agents, dashboard features, and participant applications must follow these principles. If older documentation conflicts, this document wins until the conflict is corrected.

## Domain model

Parlando models three levels:

- A **game** is compiled mechanics plus its domain types.
- An **experiment** is one dashboard-managed, versioned configuration and data-collection context for a game.
- A **session** is one play-through within an experiment.

A research **study** may contain several experiments or work outside Parlando. It is not a Parlando runtime entity and must not be used as a synonym for experiment or session in APIs.

A session has exactly two player roles: `PlayerRole::A` and `PlayerRole::B`. A role does not say whether its controller is human or automated. Do not add a public pairing-mode taxonomy to game code.

## One authoritative state, role-safe views and observations

Each Wasm instance owns the authoritative state of one game session. The host retains the information needed to recover the last committed frame. Participants and agents never receive that state. They learn about the game only through two kinds of game-defined value, and human and automated players receive exactly the same values.

A **view** (`ViewA`, `ViewB`) is the complete domain information that one role is entitled to know at a moment in the game. It is a function of the state alone. A role receives its view when it starts, whenever it reconnects, and with every transition it is notified of. Because a view depends only on the state, a reconnecting participant can resume from its current view without any record of what happened while it was away.

An **observation** (`ObservationA`, `ObservationB`) is what one role perceives of one accepted transition. `step` produces it, so it can depend on the action as well as on the states before and after it. The two kinds of value answer different questions: a view says what is true now, and an observation says what the role noticed happen. A game should report a perceived event through an observation rather than by storing the last action in its state merely so that a view can show it.

Accepted actions are never delivered to participants or agents, not even to the actor. A role is notified of an accepted transition according to one rule, which live sessions and headless runs share:

- the actor is always notified, which is its acceptance signal;
- the other role is notified exactly when the game gave it an observation or the compact encoding of its view changed.

A notice consists of the role's optional observation and its resulting view. A role that is not notified receives nothing at all: no message, no agent callback, and no decision opportunity. The game therefore controls not only what each role learns about a transition but also whether the role can tell that the transition happened. A private action, such as an edit to a role's own notes, should produce no observation and leave the partner's view unchanged.

Games must make information boundaries explicit in their views and observations. Tests should treat absence of private information as a security property, including the absence of a notice. At normal game completion, both roles receive the same shared `Completion`. A frontend decides how to present a notice; delivery does not dictate presentation.

The shared `Game::Completion` sent at termination carries the game-specific public result, such as win/loss, winner, and scores. Parlando does not impose a universal result schema. Role-private terminal facts belong only in the final view.

## Actions change state; messages communicate

A player action is a typed proposal to change game state. Every action, whether submitted by a human or agent, passes through the guest’s `step(actor, action)`. That operation combines authorization, rule validation, and transition so they cannot drift.

A message is text sent from one player to the other. It does not invoke game mechanics and cannot change state by itself. An agent may use a received message when choosing a later action, just as a human may, but the state changes only when that action is accepted.

Expected rule failures use stable rejection codes. They are distinct from runtime failures. Codes are machine-readable domain identifiers, not localized presentation strings or diagnostic channels.

## Games and agents are presentation-agnostic

Game states, actions, views, observations, completions, rejection codes, and transition metadata are structured domain data. They must not assume:

- that either player is human;
- that a browser, React, text terminal, voice interface, or any other presentation exists;
- how a human-readable sentence, animation, color, sound, or control is rendered; or
- what language or accessibility mode a participant uses.

Agents consume the same role-safe views and observations as humans. Agent callbacks describe domain occurrences: initial view, perceived transition, other-player message, and opportunity to respond. They do not describe UI events.

Human presentation belongs in the participant application. It derives labels, prose, animation, and accessibility behavior from structured views and observations.

## The server is frontend-neutral

The Rust server must not depend on React or on the implementation of a participant frontend. Its external participant boundary is a documented, versioned HTTP/JSON/WebSocket protocol with explicit compatibility failure.

`@coli-saar/parlando-client` is a convenient implementation of that protocol for custom browser applications. Its React entry point provides `ParticipantApp` as a simple way to build React frontends. Neither package defines server semantics, and using them is optional.

The experiment owns the communication mode. The server enforces typed or speech input and delivers conversation to an agent as speaker and text. The participant application supplies the corresponding `CommunicationWidget`, including its behavior and default CSS. A game can place and style the widget alongside its task controls without adding conversation to its action, view, or observation schema.

Serving compiled participant assets from `Server::participant_app` is a deployment convenience, not architectural coupling. The protocol must remain implementable by a separately hosted or non-React client without changing the game semantics or server protocol.

The current `Server` builder supports same-origin assets and deployments that put a frontend and
server behind one reverse-proxy origin. It does not expose an allowed-origin policy for a browser
frontend hosted on a different origin. Cross-origin browser deployment is therefore unsupported.
A future public contract would need a narrow origin allowlist; exposing the complete internal server
configuration is not an acceptable substitute.

The protocol carries role-specific notices of accepted transitions, messages, presence, shared completion, and narrow capabilities. It does not carry submitted actions, authoritative state, generic presentation events, server credentials, provider configuration, or storage records.

## Agent lifecycle

Agent construction precedes game delivery. `Factory::create(context).await` receives role, deterministic seed, and agent-owned settings, allowing an agent to initialize resources without a view. Only after construction succeeds does the runtime create the session's initial game state and call `Agent::start(view)`.

This mirrors a human participant entering before receiving game information and avoids requiring game initialization to wait before agent initialization can begin. Subsequent transitions the agent is notified of call `observe_transition` with its observation and view; other-player messages call `observe_message`; normal game termination calls `finish` with the shared completion before `shutdown`; and `respond` may produce one non-empty action, message, or combined response. `finish` communicates domain information, while `shutdown` releases resources.

Completion of `create` defines construction readiness, and the runtime applies the selected agent's
action timeout to that await. The public lifecycle has no separate readiness signal,
initialization-specific timeout, or isolation for synchronous model loading. Implementations must
complete asynchronous construction within the action-timeout budget. The runtime preserves callback
ordering and runs inbox removal and `shutdown` on terminal exit paths.

## Determinism and replay

Given the same typed game configuration, recorded seed, initial state, and accepted action sequence, a game should produce the same states, views, observations, transition metadata, and completion. Randomness must be derived from the supplied seed and represented sufficiently in state for replay and diagnosis.

Game mechanics should be pure and must not perform I/O in `step`. External model calls and services belong to agents or runtime facilities, not game transitions.

## Dashboard and durable logs are legitimate extension points

Minimizing the public API does not mean preventing a game or compiled agent from contributing useful administration and analysis data. Supported extension points are narrow:

- `GameMetadata` identifies the compiled game and build.
- The game schema describes game-owned settings. Seeded initialization checks their semantics.
- `agent::Definition` and `agent::ConfigField` describe compiled agent choices and their settings.
- `Game::metadata` contributes optional role-neutral structured data to a runtime-owned accepted-transition record.
- `Game::Completion` contributes the structured terminal result.

Parlando owns event ordering, timestamps, actor/action recording, persistence, privacy enforcement, dashboard transport, and export. Games must not receive storage handles or dashboard internals to bypass those policies.

## Configuration ownership

Game code knows only `Game::Config`. Agent factories know only their own `Context::settings`. The dashboard and runtime own participant information and consent copy, access, pairing, capacity, session lifecycle limits, privacy, voice, transcription, TTS, and deployment policy.

There is no configurable participant title. The standard participant application uses functional headings for lifecycle screens, while each game frontend owns its game-specific title and presentation. Do not reintroduce a participant page, page configuration, or title object merely to carry display text.

In particular, there is no public `StudyConfig`, participant-page configuration object, session-limits object, provider configuration, or pairing-mode type in the game-author API. The server builder exposes only process composition needed before the dashboard opens: game metadata, storage location, optional participant assets, registered agent factories, public origin, and listening address.

## Preserve durable data and historical dashboard access

Parlando upgrades database schemas automatically when the server starts. Each database records its schema version, and the server walks an ordered chain of upgrade steps, one per version, from the stored version to the current one. Before the first step it writes a consistent backup beside the database; each step runs in its own transaction, which also records the new version, so an interrupted upgrade resumes from the last completed step on the next start. The backup is the rollback boundary. A schema change therefore always ships as one new step that converts existing data to the new design and removes what it supersedes; the application reads only the current schema and keeps no compatibility readers for older ones.

The server listens while it upgrades. Until every database is current, `/` shows a progress bar, `/health` reports success so that platform health checks pass, and every other route, including sign-in, answers `503 Service Unavailable`. On a deployment host, a game whose database cannot be upgraded stays offline with the reason shown on the dashboard, and every other game starts normally. A database written by a newer release, or by a release older than the oldest version the chain covers, is never modified.

Code and schema changes must preserve dashboard access to every stored experiment. An older experiment may become invalid under current configuration rules, but the dashboard must still show the experiment, all of its sessions, and its configuration. The configuration must remain editable so an experimenter can bring it forward. Validation may mark the experiment invalid and must prevent new sessions until the configuration is corrected; validation must never make historical data or the configuration editor unavailable.

Dashboard read paths therefore tolerate configurations that are structurally readable but invalid under current rules. Runtime construction, activation, and configuration saves remain strict. Any schema change must include compatibility tests that exercise an older stored experiment through session listing and configuration display/editing, not only tests that open a newly created database.

## Public API discipline

A symbol is public only when downstream game, agent, or participant-application authors need a supported contract. Use by Parlando's dashboard, internal binaries, storage, or tests does not justify public exposure.

Prefer domain operations over bags of implementation options. Prefer one operation that enforces an invariant over two operations callers must order correctly. Prefer adding a focused extension when a real integration needs it over publishing speculative provider or storage abstractions.

Do not preserve obsolete public aliases merely to carry two vocabularies indefinitely. A breaking
removal requires explicit versioned migration guidance, and supported contracts should otherwise
remain stable within their compatibility window.
