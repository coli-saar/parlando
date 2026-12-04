# Export format

The dashboard's **Data** tab exports an experiment as a single file in the format `parlando.corpus.v1`. [Export and analyze the corpus](../guides/data/export-and-analyze-the-corpus.md) explains how to obtain and use it; [What the data looks like](../overview/what-the-data-looks-like.md) shows a complete example. This page specifies the format. A JSON Schema of it is served by every host at `/e/GAME~EXPERIMENT/api/admin/export-schema` and is included in the repository as [`rust-server/src/app/corpus-export-schema-v1.json`](../../rust-server/src/app/corpus-export-schema-v1.json).

The export contains the sessions of official intake. Sessions started in **Local preview** or **Test through Prolific** are excluded. An archived experiment must be unarchived before it can be exported.

## Encodings

The same content is available in three encodings:

- **JSON**: one object, specified below;
- **YAML**: the same object in YAML;
- **CSV**: two columns, `table` and `row_json`. Each row holds one JSON object in `row_json`: one `manifest` row with the header fields, one `experiment` row with the experiment object without its sessions, and one `session` row per session.

## Header

| Field | Value |
| --- | --- |
| `export_schema_version` | `"parlando.corpus.v1"` |
| `export_variant` | `"corpus"` |
| `release_status` | `"corpus_candidate"`: the file has not been reviewed for publication |
| `content_review_required` | `true`: messages may contain personal information and must be reviewed before release |
| `privacy_contract_version` | The privacy contract under which the data were collected, currently `"2"` |
| `data_inventory` | Counts of `participants`, `sessions`, `events`, `actions`, `messages`, and `logs` in the file |
| `experiment` | The experiment object |

## Experiment

| Field | Meaning |
| --- | --- |
| `experiment_id` | The experiment ID |
| `game.version` | The version of the game currently installed |
| `configuration` | The game configuration (the `game` section) of the experiment's current configuration revision |
| `participants` | All participants who took part in an exported session |
| `sessions` | The sessions |

The configuration of the other sections, and of earlier revisions, is not exported; each session records the number of its revision (`config_revision`). [Record provenance and archive a study](../guides/data/provenance-and-archiving.md) describes how to keep the full revisions.

## Participants

| Field | Meaning |
| --- | --- |
| `participant_id` | A pseudonymous three-word identifier, for example `tenderly-cedar-meerkat`, unique within the experiment. It is not the Prolific ID. |
| `kind` | `"human"` or `"agent"` |
| `agent_identity` | `null` for a human. For an agent: `factory_id`, `agent_name`, `agent_version`, and `configuration_fingerprint`, a hash of the agent's settings. |

For a remote agent, `agent_name` and `agent_version` are those of the `remote_grpc` factory (`remote-agent`, `parlando-agent-v6`), not of the program behind the endpoint. Only `configuration_fingerprint` distinguishes two remote agents with different settings.

## Sessions

| Field | Meaning |
| --- | --- |
| `session_id` | A three-word identifier, for example `softly-autumn-mesa`; the same as in the dashboard |
| `participants` | Exactly two entries of `participant_id` and `role` (`"A"` or `"B"`) |
| `metadata` | See below |
| `completion` | The completion record returned by the game, or `null` if the game did not end |
| `events` | The events, see below |

`metadata` contains

| Field | Meaning |
| --- | --- |
| `game_version` | The game version under which the session ran |
| `config_revision` | The configuration revision under which the session ran |
| `mode` | The intake path: `"direct"` or `"prolific"` |
| `status` | The outcome, see below |
| `time_to_start_ms` | Time from the creation of the session to the start of the game |
| `duration_ms` | Time from the start of the game to the end of the session; `null` while it is running |

The status is one of

| Status | The session ended because |
| --- | --- |
| `completed` | the game ended with a completion |
| `abandoned` | a participant left |
| `expired` | a participant did not reconnect in time, the session was idle too long, it exceeded its maximum lifetime, or the partner was unavailable |
| `failed` | Parlando ended it (technical failure), including restarts of the host |
| `playing` | it was still running at the time of the export |

## Events

Events are listed in the order of `index`, which starts at 1 and is shared by all kinds of events in a session. Every event has

| Field | Meaning |
| --- | --- |
| `index` | Position in the session |
| `game_time_ms` | Milliseconds since the start of the game |
| `kind` | `"action"`, `"message"`, or `"log"` |
| `participant_id`, `role` | The actor |

### Actions

Only accepted actions are exported.

| Field | Meaning |
| --- | --- |
| `action` | The action, in the JSON form that the game declares |
| `transition_metadata` | The metadata that the game's rules returned with the transition, or `null` |
| `state` | Reserved; always `null` in the current version |

### Messages

| Field | Meaning |
| --- | --- |
| `origin` | `"typed"` for typed chat, `"voice_transcript"` for a transcribed spoken utterance, `"agent"` for a message of an agent |
| `text` | The text |
| `utterance_timing` | Speech only: `origin` (`"game_clock"`), `start_ms`, and `end_ms` of the utterance on the same clock as `game_time_ms` |
| `tokens` | Speech only: the recognized words and punctuation, each with `kind` (`"word"` or `"punctuation"`), `text`, `start_ms`, `end_ms`, and optionally `confidence` between 0 and 1 |

The timings of tokens are estimates of the speech recognizer.

### Logs

| Field | Meaning |
| --- | --- |
| `source` | `"game"`, `"agent"`, or `"client"` |
| `participant_id`, `role` | The role the entry concerns, or `null` |
| `text` | The log text |

Logs are entries that the game's rules (`source: "game"`, without a participant), an agent (`"agent"`), or the game's browser code for one participant (`"client"`) wrote with their logging functions, for example an agent's prompt and reply, or which part of the instructions a participant opened.

## What is not exported

The export deliberately omits

- rejected actions. The host records only their rejection code, size, and a hash, which the dashboard's session log shows;
- the views of the participants, which can be recomputed only by replaying the game in the dashboard;
- the session seed;
- audio. Parlando does not store audio;
- consent records, Prolific IDs, and other technical identifiers, which the host keeps separately for its privacy functions.

[Replay and inspect sessions](../guides/data/replay-and-inspect-sessions.md) describes how to work with what is only available on the host.
