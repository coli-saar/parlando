# Participant client library

The npm package `@coli-saar/parlando-client` provides the participant side of a game: entry, consent, the waiting room, the conversation, the microphone, the connection to the host, the final screen, and replay. [Build the participant interface](../guides/build/build-the-participant-interface.md) explains how a game uses it; this page lists the API of version 0.8.0.

The package has two entry points:

| Import | Contents |
| --- | --- |
| `@coli-saar/parlando-client/react` | `ParticipantApp` and the React components. This is what a game normally uses. |
| `@coli-saar/parlando-client` | `ParticipantClient`, a framework-independent client of the [participant protocol](participant-client-protocol.md), and the protocol types |

## `ParticipantApp`

```tsx
<ParticipantApp<View, Action, Completion, Observation>
  renderGame={(snapshot) => ...}
  renderCompletion={(completion) => ...}
  communicationPlacement="default"
/>
```

Renders the complete participant lifecycle, or the dashboard's replay when the page is opened as a replay.

| Prop | Required | Meaning |
| --- | --- | --- |
| `renderGame(snapshot)` | yes | Renders the game for a `GameSnapshot` |
| `renderCompletion(completion)` | no | Renders game-specific content on the final screen after a completed game |
| `communicationPlacement` | no | `"default"`: the conversation panel is shown below the game. `"game"`: the game renders exactly one `CommunicationWidget` itself. |
| `baseUrl` | no | The experiment's base URL; by default derived from the page's address |

## `GameSnapshot`

| Field | Type | Meaning |
| --- | --- | --- |
| `sessionId` | `string` | The session's public identifier |
| `role` | `"A" \| "B"` | The player's role |
| `view` | `View` | The role's current view |
| `transition` | `{ id: number, observation?: Observation } \| null` | The last transition the role perceived; `observation` is present only if the game reported one. `id` is distinct for every transition. `null` for an initial or resynchronized view. |
| `availableActions` | `Action[] \| null` | Legal actions, if provided; `null` in the current version |
| `interactionEnabled` | `boolean` | `false` while the connection is being restored and during replay |
| `recruitmentSource` | `"direct" \| "prolific" \| "local_preview" \| null` | How the participant was admitted; `null` during replay |
| `act(action)` | `(Action) => Promise<ActResult>` | Submits an action |
| `log(text)` | `(string) => boolean` | Writes `text` to the session's research log, attributed to this participant (source `client`). The entry reaches no other player and changes nothing in the game. Returns `false`, and drops the entry, when the connection is not available or during replay. Requires a host running Parlando 0.8.0 or later. |

`ActResult` is `{ status: "accepted", observation? }`, `{ status: "rejected", code }`, or `{ status: "superseded" }`. `superseded` means that the action was not delivered or that its connection was replaced; the next view is authoritative, and the action must not be resubmitted on the assumption that it failed.

## Components

| Component | Props | Use |
| --- | --- | --- |
| `CommunicationWidget` | `className?` | The conversation: message history and text field in typed mode, microphone controls in speech mode. Render it once inside `renderGame` when `communicationPlacement="game"`. |
| `MicrophoneLevelMeter` | | A level meter for the participant's microphone |
| `MicrophoneMuteButton` | | The mute toggle |
| `TranscriptionProgress` | | The state of speech recognition |
| `PartnerReconnectNotice` | `deadlineAt` | Notice and countdown while the partner is disconnected |
| `ProlificHandoff` | `handoff` | The completion code and the link back to Prolific |
| `ReplayPlayer` | `replay`, `renderGame`, … | Plays back a `SessionReplay`. `ParticipantApp` uses it for the dashboard's replay. |

The microphone components are used by interfaces that arrange the speech controls themselves; `CommunicationWidget` already contains them.

## `ParticipantClient`

`new ParticipantClient({ baseUrl? })` implements the HTTP part of the [participant protocol](participant-client-protocol.md): `getExperiment()`, `register()`, `acceptConsents(decisions)`, `getGameSession(sessionId)`, `getAudioSession(sessionId)`, `sendMessage(socket, text)`, and related calls. It is intended for interfaces that do not use React. Such an interface must implement the participant lifecycle itself, including leaving and the final screen with any Prolific return; using `ParticipantApp` is strongly recommended.

## Replay types

`SessionReplay` is the payload of the dashboard's replay: the experiment and session IDs, the communication mode, and for each role a list of `ReplayFrame`s with `event_index`, `game_time_ms`, `view`, `transition`, the `conversation` up to that point, and `completion`.
