# 7. Collect and analyze sessions

The final chapter switches the pilot experiment from testing to official intake, collects a few research sessions, exports them, and analyzes them in Python. The analysis relates the Builder's clarification questions to the moves that follow them. It is small, but it has the shape of most analyses of Parlando data: it walks through the interleaved messages and actions of each session and uses the information that the rules recorded to interpret them.

## Open official intake

Sessions played during a local preview are marked as testing and excluded from the research export. To collect research sessions, open the experiment's intake:

1. In the `pantry-pilot` experiment, choose **Stop** to end the preview.
2. Open **Start experiment** and choose **Start** next to **Official intake**. The experiment's status becomes **Active**.
3. Play a few sessions in two browser profiles as before, or invite colleagues to the participant URL. To reach people outside your computer, the host must run on a server; see [Run Parlando on a server](../guides/run/run-parlando-on-a-server.md).

![The experiment header during official intake. The status is Active, and the header offers Open, Copy URL, Pause intake, and Complete.](../images/screenshots/experiment-active.png)

**Pause intake** stops admitting new participants and lets running sessions finish. **Complete** ends the experiment for good. Real studies normally add consent statements and Prolific recruitment before opening intake. These are covered in [Consent and data-protection documentation](../guides/run/consent-and-data-protection.md) and [Recruit participants through Prolific](../guides/run/recruit-through-prolific.md).

## Export the corpus

Open the **Export** tab, choose **JSON** as the format, and choose **Download export**. The file is named after the experiment, for example `pantry-pilot-corpus-v1.json`.

![The Export tab with the data variant Corpus candidate and the format JSON selected.](../images/screenshots/export-tab.png)

The export contains every research session that entered gameplay. Each session lists its participants with their roles, its completion, its metadata, and its events in order. The following excerpt shows a session in which the Builder asked for clarification:

```json
{
  "session_id": "softly-autumn-mesa",
  "completion": {
    "correct": 3, "slots": 3, "moves": 3,
    "target": ["green jar", "blue jar", "green tin"],
    "shelf": ["green jar", "blue jar", "green tin"]
  },
  "metadata": { "status": "completed", "duration_ms": 9343, "game_version": "0.1.0", "config_revision": 2 },
  "events": [
    { "index": 10, "game_time_ms": 4257, "kind": "message", "role": "A", "text": "Middle: the blue one." },
    { "index": 11, "game_time_ms": 5107, "kind": "message", "role": "B", "text": "Jar or tin?" },
    { "index": 12, "game_time_ms": 5957, "kind": "message", "role": "A", "text": "jar." },
    { "index": 13, "game_time_ms": 6807, "kind": "action", "role": "B",
      "action": { "type": "place", "item": "blue jar", "slot": 1 },
      "transition_metadata": { "correct_slots": 2 } }
  ]
}
```

The excerpt omits some fields for brevity. Participants are identified by pseudonymous labels such as `tenderly-cedar-meerkat`, sessions by labels such as `softly-autumn-mesa`. `game_time_ms` is the time since the game started, in milliseconds. Every action carries the metadata that Pantry's rules recorded for it, here the number of correct slots after the move. Because the completion contains the target, the analysis can also evaluate each placement directly. [What the data looks like](../overview/what-the-data-looks-like.md) and the [export format reference](../reference/export-format.md) describe the export completely.

## Analyze the sessions

The script [`games/pantry/analysis/analyze.py`](../../games/pantry/analysis/analyze.py) reads the export, summarizes each session, and finds every question the Builder asked. For each question it locates the Builder's next move and uses the metadata to decide whether that move improved the shelf.

```python
def summarize(session: dict) -> None:
    events = sorted(session["events"], key=lambda event: event["index"])
    messages = [event for event in events if event["kind"] == "message"]
    moves = [event for event in events if event["kind"] == "action" and event["action"]["type"] != "finish"]
    outcome = session["completion"] or {}
    print(f"{session['session_id']}: {session['metadata']['status']}, "
          f"{outcome.get('correct')}/{outcome.get('slots')} correct, "
          f"{len(messages)} messages, {len(moves)} moves")

    correct = 0  # correct slots before the next move
    for position, event in enumerate(events):
        if event["kind"] == "action" and event.get("transition_metadata"):
            correct = event["transition_metadata"]["correct_slots"]
        if event["kind"] == "message" and event["role"] == "B" and event["text"].rstrip().endswith("?"):
            following = next((later for later in events[position + 1:]
                              if later["kind"] == "action" and later["action"]["type"] != "finish"), None)
            if following is None:
                print(f"  question {event['text']!r}: no move followed")
                continue
            after = following["transition_metadata"]["correct_slots"]
            delay = following["game_time_ms"] - event["game_time_ms"]
            verdict = "improved the shelf" if after > correct else "did not improve the shelf"
            print(f"  question {event['text']!r}: next move {delay} ms later {verdict}")
```

Run it on the export:

```sh
python3 games/pantry/analysis/analyze.py pantry-pilot-corpus-v1.json
```

```text
3 sessions in pantry-pilot

softly-autumn-mesa: completed, 3/3 correct, 5 messages, 3 moves
  question 'Jar or tin?': next move 1700 ms later improved the shelf

plainly-winter-constellation: completed, 3/3 correct, 2 messages, 3 moves

calmly-mint-wave: completed, 2/3 correct, 4 messages, 3 moves
```

Identifying questions by a trailing question mark is crude, and a real study would annotate the dialogue acts. The structure of the analysis, however, carries over: the export gives the exact interleaving of what was said and what was done, and the metadata recorded by the rules connects each action to the task.

## Look at a session again

Numbers summarize; replay shows what happened. Open a session in the dashboard and choose **Replay**. Step through the events with the arrow buttons and switch between **Player A view** and **Player B view** to see the moment of the clarification question from both sides.

![The replay of a research session from the Builder's perspective. The timeline at the bottom shows the current event and the selected viewpoint.](../images/screenshots/replay-builder.png)

## Where to go from here

You have built a game, tested it, piloted it with people and with an agent, and analyzed the data. The guides treat each of these steps in more depth:

- [Write the game rules](../guides/build/write-the-game-rules.md), including the Rust version of Pantry.
- [Write an agent](../guides/agents/write-an-agent.md) and [Use a language model as a player](../guides/agents/use-a-language-model-as-a-player.md).
- [Configure an experiment](../guides/run/configure-an-experiment.md), [Choose typed chat or speech](../guides/run/choose-typed-chat-or-speech.md), and [Recruit participants through Prolific](../guides/run/recruit-through-prolific.md).
- [Export and analyze the corpus](../guides/data/export-and-analyze-the-corpus.md).
