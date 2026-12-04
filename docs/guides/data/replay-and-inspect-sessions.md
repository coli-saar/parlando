# Replay and inspect sessions

The export records what the players did and said. It does not show what each player saw at each moment, which is often what is needed to understand an utterance: a referring expression that seems ambiguous in the transcript may have been unambiguous on the speaker's screen. Parlando can reconstruct each role's screen at every point of a recorded session, because the game is deterministic: given the configuration, the seed, and the sequence of accepted actions, the rules produce the same views again. This guide describes the dashboard's two tools for inspecting sessions, the session log and the replay.

## The session log

Selecting a session in the experiment's **Sessions** tab shows its participants, its outcome, and its **Session log**: the messages, actions, and system events in order, each with its time since the start of the game. Role A is shown in blue and role B in orange.

![The session log with Messages only selected, showing the dialogue of a Pantry session.](../../images/screenshots/session-log-messages-only.png)

Three switches control what the log shows:

- **Messages only** shows the dialogue alone.
- **Game/agent logs** adds the lines that the game and agents wrote to the session log.
- **Setup events** adds the events before the game began: entry, consent, pairing.

Rejected actions appear in the log with the game's rejection code. They are not part of the corpus export, so the log is the place to study them, for example to find out which moves participants attempted that the rules did not allow.

In sessions with speech, the log can show whole **Utterances** or individual **Tokens**. Each token shows its end time and duration; hovering over it shows the utterance it belongs to and, for recognized speech, the recognizer's confidence.

## The replay

**Replay** in the session view opens the session in the game's own participant interface, as one of the two roles saw it. A control bar at the bottom of the page steps backward and forward through the events, plays the session in real time, or jumps to a point on the timeline, and the selector below it switches between **Player A view** and **Player B view**.

![The replay of a Pantry session from the Director's perspective, after the Builder's third move. The control bar at the bottom shows the position in the session and the selected viewpoint.](../../images/screenshots/replay-director.png)

The replay shows exactly the view and the messages that the selected role had at the chosen point: the Director's replay shows the target and the Director's status line, the Builder's replay shows the shelf. Comparing the two at the moment of a clarification question shows what each player could and could not see when it was asked.

![The same session from the Builder's perspective.](../../images/screenshots/replay-builder.png)

The replay is reconstructed, not recorded: Parlando runs the session's recorded actions through the game's rules again. It therefore uses the game version that is currently installed. If the game has been updated since the session was played, and the update changed the rules or the views, the replay of an earlier session may differ from what the participants saw. See [Update a game during a study](../run/update-a-game-during-a-study.md#replays-of-earlier-sessions).

## Inspecting sessions outside the dashboard

The replay is available only in the dashboard. Annotators who need the visual context of each utterance, for example to annotate referring expressions, can use it directly. Analyses that need the context programmatically cannot reconstruct it from the export alone: the export contains the configuration and the actions of every session, but not the seed from which the game drew its random content. A game intended for such analyses should therefore record what the analysis needs, either in the metadata of each action or in the completion. Pantry, for instance, records the target arrangement in its completion, so that every move can be evaluated from the export.
