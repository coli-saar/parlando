# Pilot an experiment and open intake

Every experiment has an **intake state**, which determines whether participants are admitted and whether their sessions count as research data. This guide describes the states, how an experiment moves between them, and a procedure for piloting that exercises the parts of a study most likely to fail.

## Intake states

| State | Participants admitted | Sessions are | Configuration editable |
| --- | --- | --- | --- |
| Inactive | No | — | Yes |
| Testing | Yes | Testing sessions, excluded from the corpus export | No |
| Active | Yes | Research sessions | No |
| Completed | No | — | No |
| Archived | No | — | No |

A new experiment is inactive. **Start experiment** opens a menu with the ways to start it:

![The Start experiment menu of an inactive experiment, with Local preview and Official intake.](../../images/screenshots/experiment-start-menu.png)

- **Local preview** puts the experiment into the testing state and admits anyone with the participant URL.
- **Test through Prolific**, shown when Prolific is enabled, puts it into the testing state but admits only verified Prolific participants. See [Recruit participants through Prolific](recruit-through-prolific.md).
- **Official intake** makes it active.

Each option shows whether the experiment is ready for it. An experiment whose configuration lacks something that the option requires, such as an API key for an enabled speech service or a verified Prolific study, cannot be started in that way, and the menu names the problem.

A testing experiment is returned to inactive with **Stop**, an active one with **Pause intake**. Pausing does not end sessions in progress; participants who are already playing can finish. **Complete** ends an active experiment permanently: it admits no more participants and its configuration can no longer be changed. **Archive** hides a completed or inactive experiment from the default list; **Unarchive** restores it.

The participant URL is the same in all states. **Copy URL** copies it, and **Open** opens it in a new tab.

When the host restarts, every experiment's intake is closed. Reopen intake explicitly for the experiments that should continue.

## Testing sessions and research sessions

Testing sessions are recorded completely and are visible in the dashboard, where they are marked **Testing**. They can be inspected and replayed like research sessions. The corpus export excludes them, so a pilot does not contaminate the data. Because the same experiment can be tested and then opened for data collection, the configuration that was piloted is exactly the configuration that collects data, provided nothing was changed in between. If it was, the session's `config_revision` in the export shows which revision each session ran under.

## A pilot procedure

The following checks address the parts of a study that are not tested by the game's own tests. They are best performed on the host and under the address that participants will use.

**The participant procedure.** Enter through the participant URL in a browser in which you are not signed in to the dashboard. Read the entry page, the participant information, and the consent items as a participant would. Decline a required consent item once and check what happens.

**Pairing and timing.** Enter with two independent browsers, such as two browser profiles or a normal and a private window. Check that the second participant is paired with the first. Enter with only one browser and let the waiting timeout expire. Leave a game in progress, and close a browser tab and reopen it within the reconnect grace period.

**The game.** Play to the end in both roles and check the final screen. Try actions that the rules should reject.

**The communication mode.** In a speech experiment, follow the checks in [Choose typed chat or speech](choose-typed-chat-or-speech.md#piloting-speech).

**The agent.** In a human–agent experiment, follow the checks in [Pair participants with an agent](pair-participants-with-an-agent.md#piloting).

**The data.** Open each pilot session in the dashboard, read its log, and replay it from both roles' perspectives. Testing sessions do not appear in the corpus export, so the export itself cannot be checked with them. Instead, **Clone** the experiment to a separate experiment, such as `pantry-exportcheck`, open official intake on the clone, play a few sessions, and export it. Running the planned analysis on this export before data collection is the most reliable way to detect a missing field. Keep or delete the clone's data as your procedures require.

## Opening intake

When the pilot is complete, stop the testing state, make any last changes to the configuration, and start **Official intake**. Distribute the participant URL, or publish the Prolific study. Record the experiment ID, the configuration revision, and the game's package revision together; see [Record provenance and archive a study](../data/provenance-and-archiving.md).

During data collection, [monitor the experiment](monitor-a-running-experiment.md). When enough sessions have been collected, choose **Pause intake**, wait until the sessions in progress have ended, and then **Complete** the experiment.
