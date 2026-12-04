# Export and analyze the corpus

The **corpus export** is the form in which the data of an experiment leave Parlando for analysis. It contains, for every research session, the participants and their roles, the interleaved sequence of messages and actions with their times, the information that the game's rules recorded about each action, the outcome, and the session's provenance. This guide describes how to obtain the export, how it is organized, and how to approach its analysis. The [export format reference](../../reference/export-format.md) lists every field; [What the data looks like](../../overview/what-the-data-looks-like.md) walks through an annotated example.

## Download

Open the experiment's **Export** tab, choose a format, and choose **Download export**.

![The Export tab with the data variant Corpus candidate and the format JSON selected.](../../images/screenshots/export-tab.png)

The **data variant** is **Corpus candidate**, the only variant in the current version. The **format** is JSON, YAML, or CSV; the three contain the same data. The file is named after the experiment and the export schema, for example `pantry-pilot-corpus-v1.json`.

Each download is a consistent snapshot of the database at the time of the request. Exports can be made while sessions are running; sessions that are still in progress then appear with the status `playing`.

## What the export contains

The export contains every **research session** of the experiment that reached gameplay, that is, every session started under official intake in which the game began. Testing sessions, sessions that ended in the waiting room, and participants who declined consent are not included. The dashboard shows all of these.

The file has a header and the experiment:

```json
{
  "export_schema_version": "parlando.corpus.v1",
  "export_variant": "corpus",
  "release_status": "corpus_candidate",
  "content_review_required": true,
  "privacy_contract_version": "2",
  "data_inventory": { "sessions": 3, "participants": 6, "events": 23, "messages": 11, "actions": 12, "logs": 0 },
  "experiment": {
    "experiment_id": "pantry-pilot",
    "game": { "version": "0.1.0" },
    "configuration": { "slots": 3 },
    "participants": [ ... ],
    "sessions": [ ... ]
  }
}
```

`data_inventory` counts what the file contains and is a quick check of completeness. `content_review_required` and `release_status` state that the file is a candidate for a corpus, not a corpus that is ready for publication: see [Before sharing](#before-sharing) below.

`participants` lists every participant with an experiment-scoped pseudonym such as `tenderly-cedar-meerkat`, their `kind` (`human` or `agent`), and, for agents, their `agent_identity`. Each session has:

| Field | Content |
| --- | --- |
| `session_id` | A pseudonym of the dialogue, such as `softly-autumn-mesa` |
| `participants` | The two participants with their roles |
| `metadata` | `status`, `duration_ms`, `time_to_start_ms`, `config_revision`, `game_version`, and `mode` (`direct` or `prolific`) |
| `completion` | The game's completion value, or `null` if the game did not complete |
| `events` | The messages and actions, in order |

The pseudonyms are stable: exporting the same experiment again yields the same labels, so exports made at different times can be joined.

### Events

Events are ordered by `index`. Each has a `kind`, the `participant_id` and `role` of its author, and `game_time_ms`, the time since the game started in milliseconds.

A **message** event has the `text` and its `origin`: `typed`, `voice_transcript`, or `agent`. Spoken messages also have `utterance_timing` and a list of `tokens` with the start and end time of each word.

An **action** event has the `action`, in the JSON form that the game declares, and the `transition_metadata` that the game's rules returned for it. Only accepted actions are exported; rejected attempts are visible in the dashboard but not in the corpus. The field `state` is `null` in the current version.

A **log** event holds a line that the game, an agent, or the game's browser code wrote to the session log, with its `source` (`game`, `agent`, or `client`) and `text`. Agents' diagnostic output, such as the prompts and replies that a language-model agent logs, therefore appears in the export alongside the dialogue.

The **metadata** of an action is the game's means of telling the analysis what an action meant for the task. Pantry records the number of correct slots after each move, which makes it possible to evaluate every move without re-implementing the rules. When designing a game for a study, decide in advance which quantities the analysis needs and record them in the metadata or in the completion; see [Write the game rules](../build/write-the-game-rules.md).

### Status

A session's `status` is derived from how it ended: `completed` when the game was completed, `abandoned` when a participant left, `expired` when a time limit ended it, and `failed` after a technical failure. A session that is still running is `playing`, with a `duration_ms` of `null`. The two participants' individual outcomes, which can differ, are shown in the dashboard.

### CSV

The CSV format has two columns, `table` and `row_json`. Each row holds one JSON object: the `manifest` (the header fields), the `experiment` (without sessions), and one row per `session`. CSV is a container for tools that require tabular input; for analysis, the JSON form is usually easier to process.

## Analysis

The export is designed to be read with ordinary tools. A typical analysis iterates over sessions, sorts their events by `index`, and walks through them while keeping track of the task state through the action metadata. The Pantry tutorial's [`analyze.py`](../../../games/pantry/analysis/analyze.py) finds every question that the Builder asked and uses the metadata to determine whether the next move improved the shelf:

```python
import json

with open("pantry-pilot-corpus-v1.json") as f:
    corpus = json.load(f)

for session in corpus["experiment"]["sessions"]:
    events = sorted(session["events"], key=lambda event: event["index"])
    correct = 0
    for position, event in enumerate(events):
        if event["kind"] == "action":
            correct = event["transition_metadata"]["correct_slots"]
        elif event["role"] == "B" and event["text"].endswith("?"):
            ...  # find the next action and compare its correct_slots with `correct`
```

For analyses in R or with data-frame libraries, it is usually convenient to flatten the events into one table with one row per event and the session's fields repeated, and to join the completion and metadata as session-level variables.

### Exclusions

Not every session in the export is a valid observation for every analysis. The export provides what is needed to apply exclusion criteria: `metadata.status`, the completion, the participants' kinds, `config_revision`, and `game_version`. Define the criteria before data collection and apply them in the analysis script rather than by deleting data.

### Time

All times in events are on the **game clock**, which starts when the game begins, so they are comparable across sessions. Waiting time before the game is reported separately as `time_to_start_ms`. For spoken messages, `game_time_ms` is the time at which the transcript was finalized, which is after the speaker stopped; use `utterance_timing` and the token times for analyses of timing. These timings are estimates from the recognizer and the synthesizer, not manual annotations.

## Before sharing

The export contains no names, Prolific IDs, consent records, or technical identifiers. It does contain what the participants wrote and said, and participants sometimes reveal personal information in a dialogue despite the instructions. This is why the export is marked `content_review_required`. Before a corpus is shared or published, review the messages and transcripts and remove or mask identifying content. Which review is required depends on the consent that participants gave and on the institution's rules.

## Archiving the export

Keep each export file unchanged together with the date of export and the provenance information described in [Record provenance and archive a study](provenance-and-archiving.md). Derived tables should be produced by scripts from the original file, so that the derivation can be repeated.
