# Experiment configuration

This page lists every setting of an experiment configuration as of Parlando 0.8.0. The dashboard's configuration form edits these settings; each **Save new revision** stores them as one configuration revision. [Configure an experiment](../guides/run/configure-an-experiment.md) explains the form and the revision mechanism.

The field names are those of the stored configuration, which is a nested object. They appear in validation messages, in the `configuration` object of the [export](export-format.md), and in this page as dotted paths such as `session.reconnect_grace_seconds`. Unknown fields are rejected.

## What a revision contains

A configuration revision contains the sections `session`, `progress`, `direct`, `recruitment`, `communication`, `voice`, `speechmatics`, `transcription`, `tts`, `agents`, `capacity`, `privacy`, and `game`. It does not contain:

- credentials: the Speechmatics and ElevenLabs API keys and the Prolific API token, which are game settings, and the values of game secrets. Any field whose name looks like a credential (`api_key`, `token`, `password`, `secret`, or a name ending in `_api_key`, `_token`, `_password`, `_secret`) is stored empty. A game configuration that contains such a field is rejected with *looks like a credential; add it under Game secrets instead*;
- the host's own settings (`server`, `database`), which belong to the host and not to an experiment.

## Session lifecycle: `session`

| Field | Default | Constraint | Meaning |
| --- | --- | --- | --- |
| `waiting_session_timeout_seconds` | 600 | > 0 | Longest time a session waits for its second participant |
| `reconnect_grace_seconds` | 15 | 0–60 | Longest time a disconnected participant may reclaim their role |
| `session_idle_timeout_seconds` | 1800 | > 0 | Longest inactivity after the session has started before it expires |
| `session_max_lifetime_seconds` | 14400 | ≥ idle timeout | Longest wall-clock duration of a session, including waiting |

## Progress: `progress`

| Field | Default | Meaning |
| --- | --- | --- |
| `planned_sessions` | none | Target number of sessions, shown on the **Progress** tab. Must be positive if set. Reaching it does not close intake. |

## Participant access and consent: `direct`

| Field | Default | Meaning |
| --- | --- | --- |
| `enabled` | `true` | Participants may enter through the experiment URL without a recruitment provider |
| `participant_information_version` | empty | Version label of the participant information sheet |
| `participant_information_url` | empty | http(s) URL of the participant information sheet |
| `consents` | empty list | Consent items shown before the game |

The information version and URL must be set together or not at all.

Each consent item has the fields

| Field | Constraint | Meaning |
| --- | --- | --- |
| `id` | 1–128 characters, unique | Identifier recorded with the participant's answer |
| `title` | 1–500 characters | Heading shown to the participant |
| `body` | 1–20,000 characters, no `{{` or `}}` | Text shown to the participant |
| `required` | `true` / `false` | Whether the participant must agree to continue |

The dashboard offers consent templates with placeholders. A body that still contains a placeholder is rejected, so every template must be completed before the revision can be saved.

## Prolific: `recruitment.prolific`

| Field | Default | Meaning |
| --- | --- | --- |
| `enabled` | `false` | Require Prolific URL parameters at intake |
| `study_id` | empty | The Prolific study ID that this experiment accepts |
| `completion_paths.completed` | empty | Code for an ordinary completion |
| `completion_paths.partner_left` | empty | Code for a participant whose partner left |
| `completion_paths.game_did_not_start` | empty | Code when no game began for this participant |
| `completion_paths.participation_ended_early` | empty | Code when the participant's own participation ended after the game began |
| `completion_paths.technical_failure` | empty | Code when Parlando ended the session |
| `completion_paths.no_consent` | empty | Code when the participant declined consent |

Completion codes contain at most 64 ASCII letters and digits. [Recruit participants through Prolific](../guides/run/recruit-through-prolific.md) shows how session outcomes map to these paths.

## Communication: `communication`

| Field | Default | Values |
| --- | --- | --- |
| `mode` | `typed` | `typed`: players type messages. `speech`: players talk over an audio connection. |

## Voice transport: `voice`

These settings apply only when `communication.mode` is `speech`.

| Field | Dashboard label | Default | Constraint |
| --- | --- | --- | --- |
| `sample_rate_hz` | Sample rate | 24000 | must be 24000 |
| `frame_duration_ms` | Frame duration | 20 | must be 20 |
| `jitter_buffer_ms` | Playback jitter buffer (ms) | 100 | 20–5000 |
| `post_completion_seconds` | Post-game voice time | 60 | 1–3600; how long the audio channel stays open after the game ends |

The sample rate and frame duration are fixed by version 1 of the [audio transport](audio-transport.md).

## Speech recognition: `transcription` and `speechmatics`

These settings take effect when `communication.mode` is `speech` and `transcription.enabled` is `true`.

| Field | Dashboard label | Default | Constraint |
| --- | --- | --- | --- |
| `transcription.enabled` | Enable speech recognition | `false` | |
| `transcription.provider` | Recognition provider | `speechmatics` | must be `speechmatics` |
| `transcription.model` | Recognition model | `enhanced` | `enhanced` or `standard` |
| `transcription.language` | Spoken language | `en-US` | non-empty |
| `speechmatics.realtime_url` | Speechmatics realtime URL | `wss://eu.rt.speechmatics.com/v2` | ws or wss URL |
| `speechmatics.max_delay` | Maximum transcript delay | 2.0 | seconds, > 0 |
| `speechmatics.enable_partials` | Show partial transcripts | `true` | |
| `speechmatics.end_of_utterance_silence_trigger` | End-of-utterance silence (seconds) | 1.2 | > 0 |

The Speechmatics API key is a game setting. Without it, the revision can be saved, but intake cannot be opened (*Speechmatics API key is required when transcription is enabled.*).

## Text to speech: `tts`

These settings take effect when `communication.mode` is `speech` and `tts.enabled` is `true`. They give an agent's messages a synthesized voice.

| Field | Dashboard label | Default | Constraint |
| --- | --- | --- | --- |
| `enabled` | Enable text to speech | `false` | |
| `provider` | Synthesis provider | `elevenlabs` | must be `elevenlabs` |
| `model` | Synthesis model | `eleven_flash_v2_5` | non-empty |
| `voice_id` | ElevenLabs voice id | empty | required to open intake |
| `voice_name` | Voice display name | empty | |
| `base_url` | ElevenLabs base URL | `wss://api.elevenlabs.io` | ws or wss URL |
| `output_format` | Synthesis output format | `pcm_24000` | must be `pcm_24000` |

The ElevenLabs API key is a game setting. A missing key or voice ID prevents opening intake.

## Players and agents: `agents`

| Field | Dashboard label | Default | Values |
| --- | --- | --- | --- |
| `mode` | Participant pairing | `human_vs_human` | `human_vs_human` or `human_vs_agent` |
| `human_vs_agent` | | absent | required in `human_vs_agent` mode and forbidden in `human_vs_human` mode |

`agents.human_vs_agent` has the fields

| Field | Dashboard label | Default | Meaning |
| --- | --- | --- | --- |
| `factory` | Agent | none | Factory ID of the agent, for example `remote_grpc` or the ID of an installed local agent |
| `invalid_action_limit` | Invalid-action limit | 3 | Number of rejected actions after which the agent stops; > 0 |
| `seed` | Random seed | none | Seed passed to the agent as `context.seed`; random if absent |
| `config` | | `{}` | The agent's own settings |

For `remote_grpc`, `config` has two fields, which the dashboard shows as **Agent endpoint** and **Remote configuration**:

| Field | Meaning |
| --- | --- |
| `endpoint` | gRPC address of the agent service, for example `http://127.0.0.1:50051` |
| `config_yaml` | A YAML document, passed to the agent as `context.settings` |

When the invalid-action limit is reached or an agent callback fails, Parlando logs an agent error and stops calling the agent. The session itself is not ended: it remains open until the participant leaves or the idle timeout expires. [Pair participants with an agent](../guides/run/pair-participants-with-an-agent.md) discusses the consequences.

## Capacity: `capacity`

| Field | Default | Meaning |
| --- | --- | --- |
| `max_active_sessions` | 30 | Sessions running at the same time |
| `max_waiting_sessions` | 60 | Sessions waiting for a second participant |
| `max_unattached_participants` | 120 | Participants who have entered but not joined a session |
| `max_transcription_streams` | 32 | Concurrent speech-recognition streams (dashboard: *Maximum recognition streams*) |
| `storage_reserve_megabytes` | 256 | Free disk space below which no new session is admitted |

All limits must be positive. A participant who arrives when a limit is reached is turned away.

## Privacy: `privacy`

| Field | Default | Meaning |
| --- | --- | --- |
| `contract_version` | `"2"` | Version of the privacy behavior implemented by the server. It is reported in the export header as `privacy_contract_version`. Do not change it. |

## Game configuration: `game`

The game's own settings, as declared in the `config` section of its [manifest](manifests.md). The dashboard edits them as YAML and checks them with **Validate YAML**. The default is an empty object.

## Game secrets

Game secrets are named values that a game or a local agent reads at run time, such as an API key for a language model. They are edited in a separate part of the form, are write-only, and are not part of any revision or export. A setting that refers to a secret has the form `game.NAME`.

## Example

A Pantry experiment in which each participant plays with a remote agent, with all defaults omitted:

```yaml
progress:
  planned_sessions: 40
direct:
  participant_information_version: "2026-11"
  participant_information_url: https://example.org/pantry/information.pdf
  consents:
    - id: participation
      title: Participation
      body: I have read the participant information and agree to take part.
      required: true
agents:
  mode: human_vs_agent
  human_vs_agent:
    factory: remote_grpc
    invalid_action_limit: 3
    config:
      endpoint: http://127.0.0.1:50051
      config_yaml: |
        style: explicit
game:
  slots: 3
```
