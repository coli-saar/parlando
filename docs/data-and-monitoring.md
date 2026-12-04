# Data and monitoring

Parlando builds a structured research record while an experiment runs. SQLite
stores ordered game actions, messages, selected transcripts, agent behavior, and
completion outcomes according to the experiment's storage settings. The
dashboard supports live monitoring; the database-backed export is the durable
record for analysis.

## Preserve provenance

Retain the experiment ID, configuration revision, game version, and component
digest with session records. On a shared host, retain the selected package
revision as well. It identifies the component and the participant assets.
A hosted experiment ID always selects the same game package. Settings saved
while the experiment is inactive create configuration revisions. Use a new ID
for a changed build or to run study conditions independently.

## Monitor an experiment

Open the experiment from the game’s **Experiments** list or **Sessions** in a custom single-game
dashboard. Use the session record, events, and replay to inspect the
play-through. The custom single-game dashboard also includes load history and
configuration revision views. See the [experimenter workflow](web/content/manual/run/data-operations.md).

In **Sessions**, use **Prolific participant ID** to find sessions by the last
few characters of a participant's retained Prolific ID. Search results respect
the selected experiment and lifecycle filter.

The session log opens at the latest events and updates during play. Use **Older
events** and **Newer events** to inspect earlier pages, or **Latest events** to
resume live updates. Each page groups the events in its range and includes
speech timing even when the alignment was recorded later.

### Interpret load and liveness

The Load page samples the experiment runtime every five seconds and retains at
most one hour in memory. It shows admitted and waiting sessions, unattached
participants, reserved ASR streams, active agents, game/audio connections, HTTP
work, input rates and rejections, audio drops, ASR backpressure, TTS activity,
and the main SQLite, WAL, and shared-memory footprint. The history resets when
the process restarts. It is operational telemetry, not a durable research table,
and it does not appear in exports.

Each runtime session and participant role has a game-transport indicator. `live`
means a heartbeat or game message arrived within five seconds, `delayed` means
five to fifteen seconds, and `stale` means the socket is still registered but has
been quiet for more than fifteen seconds. `Disconnected` means there is no
current game socket. The server still allows up to 90 seconds before closing a
quiet socket, so a brief delayed or stale indication is diagnostic rather than a
declaration that the research session has failed. Audio is shown separately as
connected plus the age of its last frame; a participant may simply be muted, so
quiet audio is not classified as stale.

Heartbeat liveness and meaningful game activity are deliberately separate. A
healthy heartbeat proves that the browser transport is responsive, but it does
not extend the waiting, idle, reconnect, or maximum-lifetime deadline. The
liveness table shows the meaningful-activity age and the earliest applicable
lifecycle deadline so researchers can distinguish a connected but inactive
participant from a lost browser.

### Interpret lifecycle state

Inactive experiments reject new intake. Testing opens pilot intake and keeps
its sessions out of corpus exports. Active opens research intake. Completing
or archiving an experiment closes intake and preserves its records. The host
closes intake on restart. Reopen it when the condition is ready.

### Interpret the timeline

The dashboard groups durable rows into a compact operational view. Use it to find
stalled rooms, rejected actions, transcript activity, agent failures, and
completion events. Use an export when analysis depends on complete structured
payloads or exact ordering; the dashboard is a summary, not an alternative data
source.

Playback underruns remain bounded operational telemetry and are not written to the
research database. Parlando also discards device ids, device labels, user agents,
and arbitrary browser error messages. Sustained underruns may justify increasing
`voice.jitter_buffer_ms`, but a larger buffer also delays playback startup.

## Understand what is retained

Collection follows the enabled experiment modality. The host records accepted actions and can recover state through replay or checkpoints. It retains typed messages and final transcripts when those modalities produce them. Raw audio and new voice diagnostics are not retained.

Other durable records can include:

- participant creation and role assignment;
- consent declarations and participant-information evidence;
- accepted and rejected actions;
- accepted transitions with their action, each role's observation, the roles that were notified, and role-neutral metadata;
- typed and final spoken conversation messages, each stored once with modality metadata;
- agent startup, proposals, messages, and errors;
- research log entries, each with its `source`: `game` or `agent` for entries written by the session's components, and `client` for entries the game's browser code sent for one participant (see [Research log entries from the browser](client-protocol.md#research-log-entries-from-the-browser)); and
- bounded TTS operational events.

Rejected actions use bounded analytical records rather than retaining arbitrary
attacker-controlled payloads. Each record includes a stable `reason_code`, a
bounded error description, and—when an action body existed—its byte count and
SHA-256 fingerprint. Repeated equivalent violations are coalesced into bounded
per-minute aggregates so rejection monitoring cannot itself fill the database.

Completion values are game-specific. Define the shared participant-visible value
to contain terminal outcomes, scores or condition labels, and any final task state
required by the analysis that is safe for both roles. Keep role-private terminal
facts in the final view. Do not rely on reconstructing an essential outcome
solely from browser presentation.

### Research identifiers

Parlando assigns readable three-word identifiers to human participants and
dialogues. Human identifiers end in an animal noun; dialogue identifiers end in a
place or object noun. These identifiers remain stable across repeated exports of
the same experiment.

Human identifiers are experiment-scoped; Parlando does not use them to identify a
person across experiments. Agent identifiers instead record
their type, implementation name, and version, for example
`agent:space_game.back_and_forth:BackAndForthAgent@0.2.0`.

These labels support pseudonymous analysis without asking a participant for a
name. Before sharing a corpus, review participant-authored typed messages and,
when the experiment used speech transcription, final voice transcripts; remove
explicit identifying information from that participant-authored text.

## Choose an export

The dashboard provides one data variant, **Corpus candidate**, in JSON, YAML, and
CSV. It contains every research session that entered gameplay. Parlando constructs
the corpus as a new document from a fixed output-field list; new database fields
do not enter it automatically.

Each download represents one database snapshot. On a file-backed installation,
researchers can export concurrently while sessions continue to record events.
The server prepares each download in a private temporary file, so allow enough
temporary disk space for the active downloads. The server releases the database
reader before it sends the file to the browser. With an in-memory database,
preparation shares the installation’s single database connection.

The corpus retains the experiment-specific participant and dialogue labels so
repeated exports can be joined. Events and transcript boundaries use the stored
game clock, in milliseconds from game start; waiting time and session duration
are derived from lifecycle timestamps. A running session has `metadata.status`
set to `playing` and a null duration. An ended session has its elapsed gameplay
duration and a status derived from the recorded cause. Normal game completion
yields `completed`, explicit departure yields `abandoned`, a timeout yields
`expired`, and infrastructure failure yields `failed`. Logs with timestamps
before game start remain available in the dashboard session history and fall
outside the corpus event interval. Consent declarations, internal database keys,
room and connection identifiers, operational events, administrator data, and
credentials have no corpus output field.

Use export data for task success, action sequences, utterance counts, timing,
agent comparisons, transcription diagnostics, and exclusion decisions.

For new recordings, the corpus action event's `state` field is null. Parlando
records initialization inputs and replays accepted actions. Component games may
record private recovery checkpoints with individual turns. Replay uses these
checkpoints when present, and corpus exports omit their contents. Open **Replay** from the session detail to inspect either role's
view when the game build supports the recorded replay versions.

### Inspect speech and export tokens

The utterance/token selector appears only when a session contains recorded speech.
Typed-only sessions show the normal conversation log. Agent messages count as
speech only when audio publication succeeded.

Both views align all entries in one column beside the timestamp and actor
badge. Role A is blue, role B is orange, and system events use a neutral badge.
Choose **Utterances** to read whole messages or **Tokens** to expand spoken
messages into individual tokens. Speech appears in order of estimated onset.
Other events retain their event time. Turn on **Messages only** to show typed
messages and speech while hiding actions, logs, and other system events.

Each word shows its end time and duration. Hover or focus on a word to see its
parent utterance and available recognition confidence. Punctuation has no spoken duration.
Recordings without token data show a timings-unavailable notice.

A spoken message retains its formatted `text` and optional `utterance_timing`.
Human transcripts and synthesized agent messages can also contain an ordered
`tokens` array:

```json
{"kind":"word","text":"seventeen","start_ms":1400,"end_ms":1960,"confidence":1.0}
```

Each token has `kind` (`word` or `punctuation`), `text`, `start_ms`, and `end_ms`;
`confidence` is optional. Token boundaries share the game clock with
`utterance_timing`. The message's `game_time_ms` records when its final text was
committed. Human speech can precede that commit; agent speech follows it while
synthesis runs. Entity normalization can make formatted text differ from the
sequence of spoken tokens.

Human token timings are ASR estimates. Agent token timings come from the TTS
provider's character alignment, grouped into words across audio chunks. Their
speech interval starts when the server begins publishing the generated audio;
network and browser buffering can shift actual playback. Agent tokens have no
recognition confidence. Neither source provides manually annotated boundaries.

JSON and YAML preserve tokens under their parent message. CSV uses the same
nested message value in its `row_json` column. Typed messages have no speech
timings. Older human and agent messages remain visible in the token view with a
timings-unavailable notice when their token boundaries were not recorded.

## Delete participant data

Human participant cards provide a preview and confirmed deletion action. Deletion
physically removes the participant and every session in which the participant
appeared, including messages, transcripts, actions, game states, operational
events, role assignments, and consent records. The other participant's
contribution to each affected shared session is removed with the session. Live or
unfinished sessions block deletion.

Parlando performs no automatic retention deletion. The institution must define
retention, backups, and treatment of data already exported or released.

## Review the installation privacy status

The experiment Privacy tab generates a self-contained data-processing record. It
documents SQLite storage and retention, each retained data category, verified
non-retention guarantees, configured external speech services, corpus contents,
deletion, and consent evidence. It can be downloaded as Markdown for retention
with the experiment data or as JSON for tooling.

This report makes the platform's technical behavior inspectable and downloadable.
The institution adds the decisions that software cannot infer: controller,
legal basis, provider contracts, retention policy, DPO approval, and the release
assessment for a corpus candidate.

## Operational checklist

- Back up the SQLite file before migration, deletion, or redeployment.
- Keep the entire shared host store on persistent storage. The Railway container
  writes packages, accounts, and game databases under `/data/parlando`.
- Record agent type and version so exports distinguish experimental policies.
- Treat process health and active intake as separate monitoring signals.
- Protect administrator routes at the deployment boundary as defense in depth;
  Parlando still requires its own authenticated session, roles, and CSRF tokens.
