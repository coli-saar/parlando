# Monitor a running experiment

During data collection, the game's dashboard shows which sessions are running, how each session ended, and whether the host is under strain. This guide describes the views that serve these purposes and how to interpret what they show. The dashboard is a monitoring tool; the [corpus export](../data/export-and-analyze-the-corpus.md) is the record on which analyses should be based.

## Sessions

The **Sessions** tab of an experiment lists its sessions, newest first, each with its dialogue pseudonym, its state, its end reason, the number of logged events, and a **Testing** mark for pilot sessions. The filter above the list restricts it by lifecycle; the search field finds sessions by the last characters of a Prolific participant ID.

![The Sessions tab of an active experiment. The list on the left shows four sessions; the right shows the selected session with its participants and the beginning of its log.](../../images/screenshots/sessions-research.png)

Selecting a session shows:

- **Session state**, **Health**, **Purpose** (research or testing), **Recruitment** (direct or Prolific), and **End reason**;
- one card per participant with their pseudonym, role (A in blue, B in orange), kind (human or agent), and outcome, and a button for [deleting their data](../data/delete-a-participants-data.md);
- the **Session log**;
- **Replay**, which steps through the session as either role saw it; see [Replay and inspect sessions](../data/replay-and-inspect-sessions.md).

### The session log

The log lists the session's events with their game time: actions, rejected actions, messages, transcripts, and system events. It opens at the latest events and updates while the session runs; **Older events** and **Newer events** page through long sessions.

![The session log of a Pantry session, showing messages and actions of both roles.](../../images/screenshots/session-log.png)

**Messages only** hides everything but the dialogue. **Game/agent logs** adds the lines that the game and agents wrote to the session log, which is where an agent's diagnostic output appears. **Setup events** adds the events before the game began, such as consent and pairing. In sessions with speech, a selector switches between whole **Utterances** and individual **Tokens** with their timings.

### Interpreting end reasons

A session can end because the game was completed, because a participant left, because a time limit was reached, or because of a technical failure. The outcomes of the two participants are recorded separately and can differ; [Recruit participants through Prolific](recruit-through-prolific.md#the-mental-model) lists them. Before counting completed sessions, check the end reasons: a session in which one participant left after the other had finished the task may be usable for some analyses and not for others, and the exclusion criteria are the researcher's decision.

### Connection health

Each running session shows the health of each participant's connection. `live` means that the browser has been heard from within the last five seconds, `delayed` within five to fifteen seconds, and `stale` that it has been quiet for longer but is still connected; `disconnected` means that the participant has no connection. A brief `delayed` or `stale` indication is usually a network hiccup and not a failure. A connected participant who does nothing is shown as live but does not prevent the idle timeout: only accepted actions and messages count as activity.

## Progress

The **Progress** tab compares the number of completed sessions with the planned number from the configuration, or with the number of places in the linked Prolific study, and lists sessions by outcome.

![The Progress tab of an experiment, comparing completed sessions with the target.](../../images/screenshots/progress-tab.png)

Reaching the target does not close intake. Pause intake when enough sessions have been collected.

## Operations

The **Operations** page of the game's dashboard shows the state of the host process for all experiments of the game: reserved and waiting sessions, connection liveness, request and message rates, rejected inputs, audio throughput and dropped frames, the load on the speech services, and the size of the database and the free disk space. Each value is sampled every five seconds; the page keeps the last hour in memory and starts afresh when the host restarts.

![The Operations page, showing capacity, traffic, and storage for the game's host process.](../../images/screenshots/operations.png)

The capacity bars compare current use with the experiment's capacity limits. When a limit is reached, new participants are turned away. When free disk space falls below the configured reserve, no new sessions are admitted, so that running sessions can still be recorded.

In speech experiments, rising audio drops or recognition backpressure indicate that participants' connections or the recognition service cannot keep up. Persistent playback underruns may justify a larger **Playback jitter buffer**, at the cost of additional delay.

## Outside the dashboard

The dashboard does not notify anyone. For a long data-collection period, monitor the host's `/health` endpoint with an external service, monitor remote agents in the same way, and check the dashboard at the times when participants are expected. A host that has restarted has closed intake for all experiments, and the experiments must be reopened by hand.
