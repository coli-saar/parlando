# Participant client protocol

This page specifies the protocol between a participant's browser and the host, as implemented by the standard participant client (`@coli-saar/parlando-client`). Games normally use the client through its [JavaScript API](participant-client.md) and need not implement the protocol; it is documented for debugging and for alternative clients.

All paths are relative to the experiment's base URL, `/e/GAME~EXPERIMENT/`. Parlando exposes one participant lifecycle through both HTTP and the game WebSocket. The lifecycle is independent of transport state: losing a socket can pause a participant, but it does not itself mean that the participant left or that the session ended.

## Participant lifecycle

The complete participant-state inventory is:

```text
Registered -> Waiting -> Active <-> Paused
                  \         \          \
                   ----------> Ended <---
```

More precisely, `Waiting`, `Active`, and `Paused` may transition to `Ended`. `Ended` is absorbing. Repeated snapshots of the same state replace stale payload data; they are reconciliation, not lifecycle transitions.

- `Registered` means the authenticated participant has no session.
- `Waiting` contains the assigned session, role, and presence snapshot.
- `Active` additionally contains the role's `view` and available actions.
- `Paused` retains the game view and supplies a structured pause reason. Meaningful game input is rejected.
- `Ended` contains one immutable, recipient-specific result, including any recruitment handoff.

Consent is an admission guard on `Registered -> Waiting`; it is not a participant lifecycle state.

## HTTP workflow

Read `GET /api/config` before participant entry. Its `communication.mode` selects the session channel. In `typed` mode the participant can enter directly and exchange text in active play. In `speech` mode the participant prepares the microphone before entry and obtains an authenticated audio plan. A typed experiment returns a disabled audio plan without an upgrade token.

1. `POST /api/participants` creates a participant credential.
2. `POST /api/consent` records required consent decisions.
3. `POST /api/sessions` joins or reuses a session and returns `{ "participant_state": ... }`.
4. `GET /api/participant-state` returns the authoritative snapshot at any time, including after live-room cleanup.
5. `POST /api/sessions/{public_session_id}/leave` atomically ends the session and returns the caller's `Ended` snapshot.

The leave request is idempotent. A client must wait for its HTTP response before closing the socket or navigating away. Disconnecting the WebSocket is not an explicit leave.

All participant-bound HTTP requests use `Authorization: Bearer <participant credential>`. Clients never submit a role or participant identifier as authority.

## Game WebSocket

Obtain a one-use connection plan from `POST /api/sessions/{public_session_id}/game-session`, then open the returned URL with its token. Server envelopes use `protocol_version: 3`.

The server begins every connection with a targeted `participant_state` snapshot. It sends another full snapshot whenever lifecycle changes. Between snapshots, accepted transitions arrive as `transition` deltas. Other non-lifecycle payloads are `message`, `presence`, `voice_status`, `action_rejected`, and `error`.

Clients may send only:

- `ready`
- `action`, with the game action and a client-chosen `submission_id`
- `message` for participant-authored text in typed mode. Sending it in speech mode returns a nonfatal `typed_messages_disabled` error.
- `heartbeat`
- `log`, with free `text` for the session's research log. It is described below.

Explicit leave is HTTP-only. Unknown protocol versions or message variants are errors.

### Transitions and submissions

A `transition` tells one role what it perceives of one accepted transition. It contains the role's resulting `view` and, when the game reported one, its `observation`. The `observation` field is present exactly when the game reported an observation, so a present `null` is a valid observation of a unit type and differs from an absent field. A transition never contains the submitted action or the actor. The actor is always notified; the other role is notified only when the game reported an observation for it or its view changed.

Every `action` receives exactly one answer on the submitter's socket: the `transition` that accepts it, carrying the same `submission_id`, or an `action_rejected` with that `submission_id` and a reason `code`. Rejections include game-rule codes from `step` and host checks such as `session_complete`, `participant_not_active`, `invalid_action`, and `action_too_large`. The other role's copy of a transition has `submission_id: null`, so it cannot count the submitter's attempts. Submission numbers are scoped to one socket. If the socket closes first, the answer is lost; the reconnect snapshot's view is authoritative, and the client must not resubmit on the assumption that the action failed.

The standard client assigns submission numbers itself. A game calls `snapshot.act(action)` and receives a promise of `{ status: "accepted", observation? }`, `{ status: "rejected", code }`, or `{ status: "superseded" }`. The last means that the action was not sent or that its connection was replaced before an answer arrived.

### Research log entries from the browser

A game's browser code can record anything it considers worth analysing later, such as which parts of an instruction screen a participant saw, by calling `snapshot.log(text)`. The standard client sends a `log` message, and the server stores the text in the session's research log with `source: "client"` and the sending participant's role. Entries are private: the partner never receives them, and the sender receives no reply. The text has no schema, so a game that wants structure encodes it itself, for example as JSON.

The server accepts an entry only while the session is running. It stamps the entry on arrival, so its game time is the time it reached the server. The session log has no limit on entry size or count; the server persists every entry it accepts, in order. An entry that arrives outside a running session is dropped without an error. The socket's own message size limit still applies to an entry in transit. `snapshot.log` returns `false` when the client cannot send the entry now, for example while it reconnects or replays a recorded session; the client does not queue entries for later.

A `log` message requires Parlando 0.8.0 or later. An older server answers it with a nonfatal `invalid_message` error, which the standard client shows to the participant, so deploy a game that logs from the browser only to a host that runs 0.8.0 or later.

## Session and participant terminal data

The shared session lifecycle is `forming | running | ended`; pause is an orthogonal availability fact. An ended session stores a structured cause and a result for each human role in the same transaction. Participant `Ended` is the role-specific projection of that shared value.

The dashboard exposes the durable `lifecycle` and `session_end` values. The research corpus derives its session-level `metadata.status` from those fields. [Export format](export-format.md#sessions) lists the mapping.

## Client synchronization

The standard client tracks transport synchronization separately as `connecting | connected | reconnecting`. Game input is enabled only when participant state is `Active` and synchronization is `connected`. After a socket closes, the client reads `/api/participant-state` before reconnecting, so a terminal update cannot be lost in the close race.
