# What the data looks like

The product of a Parlando study is a corpus in which each utterance is placed in the sequence of game actions, and each action carries information about the task state that it produced. This page shows an excerpt from a real export of three Pantry sessions, the game of the [tutorial](../tutorial/README.md), and explains how to read it. The complete file is [`pantry-pilot-corpus-v1.json`](../examples/pantry-pilot-corpus-v1.json); the [export format reference](../reference/export-format.md) defines every field.

## One session

In Pantry, the Director (role A) sees a target arrangement of three items on a shelf and describes it; the Builder (role B) places items without seeing the target. The following is one complete session, slightly abbreviated:

```json
{
  "session_id": "softly-autumn-mesa",
  "participants": [
    { "participant_id": "tenderly-cedar-meerkat", "role": "A" },
    { "participant_id": "briskly-tidy-weasel", "role": "B" }
  ],
  "metadata": {
    "status": "completed",
    "duration_ms": 9343,
    "time_to_start_ms": 2093,
    "config_revision": 2,
    "game_version": "0.1.0",
    "mode": "direct"
  },
  "completion": {
    "correct": 3, "slots": 3, "moves": 3,
    "target": ["green jar", "blue jar", "green tin"],
    "shelf": ["green jar", "blue jar", "green tin"]
  },
  "events": [
    { "index": 8,  "game_time_ms": 2541, "kind": "message", "role": "A", "origin": "typed",
      "text": "Left slot: green jar." },
    { "index": 9,  "game_time_ms": 3408, "kind": "action",  "role": "B",
      "action": { "type": "place", "item": "green jar", "slot": 0 },
      "transition_metadata": { "correct_slots": 1 } },
    { "index": 10, "game_time_ms": 4257, "kind": "message", "role": "A", "origin": "typed",
      "text": "Middle: the blue one." },
    { "index": 11, "game_time_ms": 5107, "kind": "message", "role": "B", "origin": "typed",
      "text": "Jar or tin?" },
    { "index": 12, "game_time_ms": 5957, "kind": "message", "role": "A", "origin": "typed",
      "text": "jar." },
    { "index": 13, "game_time_ms": 6807, "kind": "action",  "role": "B",
      "action": { "type": "place", "item": "blue jar", "slot": 1 },
      "transition_metadata": { "correct_slots": 2 } },
    ...
  ]
}
```

The `participant_id` of each event, omitted above, names its author.

## Reading the excerpt

**Pseudonyms.** Sessions and participants are identified by generated three-word labels. Participant labels end in an animal, session labels in a place or object. The labels are stable across repeated exports of the same experiment and are not connected to any external identity in the export.

**One sequence for talk and action.** Messages and actions form one sequence, ordered by `index`. The excerpt shows a clarification sub-dialogue: the Director's description "the blue one" is ambiguous between the blue jar and the blue tin, the Builder asks, the Director answers, and the Builder acts. Because the move follows the answer in the same sequence, the analysis can relate the question to its effect without aligning separate logs.

**Time.** `game_time_ms` is measured from the start of the game, so times are comparable across sessions. The Builder's question in the excerpt was answered 850 ms after it was sent, and the move followed 850 ms after the answer.

**What the rules recorded.** Each action carries the `transition_metadata` that the game's rules returned for it. Pantry records the number of correctly filled slots, which rises from 1 to 2 with the move at index 13; the clarification was therefore successful. The metadata is part of the game's design: a game records whatever quantities its analysis needs, and the analysis then does not have to re-implement the rules.

**The outcome.** The `completion` is the game's final result, shared by both players. Pantry includes the target and the final shelf in it, so that every move can be evaluated against the target after the fact.

**Provenance.** `config_revision` and `game_version` identify the configuration and the version of the game under which the session ran. `mode` records whether the participants entered directly or through Prolific.

## Speech

In a speech experiment, messages are transcripts of the participants' utterances. Their `origin` is `voice_transcript`, and they carry the timing of the utterance and of each word, as estimated by the speech recognizer:

```json
{ "index": 14, "game_time_ms": 7921, "kind": "message", "role": "A", "origin": "voice_transcript",
  "text": "The green tin goes on the right.",
  "utterance_timing": { "origin": "game_clock", "start_ms": 5980, "end_ms": 7410 },
  "tokens": [
    { "kind": "word", "text": "The", "start_ms": 5980, "end_ms": 6100, "confidence": 0.99 },
    { "kind": "word", "text": "green", "start_ms": 6100, "end_ms": 6420, "confidence": 0.98 },
    ...
  ] }
```

This example is illustrative; the format is described in the [reference](../reference/export-format.md).

## What is not in the export

The export contains only research sessions that reached gameplay, and only accepted actions. Pilot sessions, rejected actions, sessions that ended in the waiting room, consent declarations, and Prolific identifiers are kept on the host and visible in the dashboard, but they are not exported. Neither are the views that each player saw; these can be inspected in the dashboard's [replay](../guides/data/replay-and-inspect-sessions.md).

[Export and analyze the corpus](../guides/data/export-and-analyze-the-corpus.md) describes how to obtain and work with the export.
