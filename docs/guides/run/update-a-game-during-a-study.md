# Update a game during a study

A host serves one version of each game at a time. Installing a new package of a game replaces the previous one for all of the game's experiments, existing and future. This is convenient during development and piloting, when the game changes frequently, but it requires care once data collection has begun, because sessions collected before and after the update were played under different rules or interfaces. This guide describes what an update changes, what it preserves, and how to keep the two versions apart in the data.

## What an update preserves and what it changes

An update replaces the game's component and its participant interface. It preserves:

- all experiments, with their IDs, participant URLs, configurations, and revisions;
- all recorded sessions and their data;
- installed local agents, provided that they are compatible with the new game.

Every session records the version of the game under which it was played, and the export reports it as `game_version`. The version is the one in the package's `game.yaml`, so increase it with every change that matters for the data. Two packages with the same version but different contents are indistinguishable in the export; only their package revisions differ.

## Procedure

The host refuses to replace a game while one of its experiments is in the testing or active state, or while participants are still connected to one of its sessions. Unfinished sessions to which nobody is connected, such as abandoned pilot sessions, are ended as technical failures with the recorded reason `game_replaced` immediately before the new package is installed; they remain in the record. To update:

1. **Pause intake** on every active experiment of the game and **Stop** every testing experiment.
2. Wait until the participants of running sessions have finished. The **Sessions** tab of each experiment shows the running sessions.
3. Install the new package, from **Games** or with `parlando deploy`. Record the package revision that the host reports.
4. If local agents are installed for the game and the update changes the game's declarations, the host refuses the package until those agents are deleted; the dashboard and `parlando deploy` offer to delete them. Rebuild the agents against the new package and install them again.
5. Open each experiment's configuration. If the new game rejects a setting of the game configuration, correct it and save a new revision.
6. Start a local preview and play one session before reopening intake.

## Keeping versions apart

When the update changes something that could affect the participants' behavior, such as the rules, the stimuli, or the instructions, the sessions before and after the update belong to different conditions. There are two ways of keeping them apart:

- **Continue the experiment.** The sessions remain in one experiment and are distinguished by `game_version` in the export. This is appropriate for corrections that do not affect the analysis, such as a fix to a typo in the interface.
- **Start a new experiment.** Complete the current experiment and create a new one, for example by cloning it. Each experiment then contains sessions of one version only, and the two can be exported and analyzed separately. This is appropriate for any change that the analysis must take into account.

In both cases, keep the package file of every version that was used to collect data. The host keeps only the current version, so it cannot reproduce an earlier version's interface or rules.

## Replays of earlier sessions

The replay in the dashboard reconstructs a session by running its recorded actions through the currently installed game. After an update, earlier sessions are replayed with the new rules and interface. If the update changed the rules or the views, the replay of an earlier session may differ from what its participants saw, or may fail. The recorded actions, messages, and outcomes in the export are unaffected. To inspect an earlier session as it was played, install the earlier package on a separate host, such as one on your own computer, together with a copy of the store.
