# Record provenance and archive a study

A study conducted with Parlando depends on several artifacts that can change independently: the game's rules and interface, the experiment's configuration, the agents, the external speech services, and Parlando itself. To report a study precisely, and to repeat or extend it later, the versions of all of them must be known for every session. Parlando records some of this information automatically. This guide describes what it records, what the researcher must record in addition, and what to archive at the end of a study.

## What Parlando records for every session

| Information | Where |
| --- | --- |
| The experiment ID | Export: `experiment.experiment_id` |
| The configuration revision under which the session ran | Export: `metadata.config_revision`; the dashboard keeps every revision |
| The game version | Export: `metadata.game_version` |
| The game configuration | Export: `experiment.configuration` (the current revision's) |
| Each agent's factory, name, version, and settings fingerprint | Export: `agent_identity` |
| Recruitment mode | Export: `metadata.mode` |
| The session's seed and the digest of a local agent's component | The host's database |

The game version is the `version` in the package's `game.yaml`. It identifies the game only if it is increased whenever the package changes. The **package revision**, a hash of the package's contents, identifies it exactly; the host reports it when the package is installed but does not export it.

## What to record in addition

For each experiment of a study, record:

- the **package revision** of the game and of every local agent, as reported by `parlando deploy --json` or shown on the **Games** page;
- the **source code** of the game and agents, preferably as a commit in a version-control repository, from which the packages were built;
- the **version of Parlando** with which the packages were built and the host was run (`parlando --version`);
- for remote agents, the version of the agent's code and, for agents that use language models, the model and its version or snapshot date, the provider, and the sampling settings;
- in speech experiments, the recognition and synthesis settings, which are part of the configuration revision, and the dates of data collection, since the providers' models change over time;
- the dates on which intake was opened and closed, and any interruption.

The configuration revisions can be read in the dashboard at any time; the YAML of the revisions used for data collection is worth copying into the study's records.

## The data-processing record

The experiment's **Privacy** tab generates a record of how the experiment processes data. Download it as Markdown at the end of data collection and archive it with the study; see [Consent and data-protection documentation](../run/consent-and-data-protection.md#the-data-processing-record).

## Archiving a study

At the end of a study, archive together:

1. the **export files**, unchanged, with their download dates;
2. the **game and agent packages** used for data collection, as ZIP files;
3. the **source code** at the commits from which the packages were built;
4. the **configuration** of each experiment, and the participant information and consent items shown to participants;
5. the **data-processing record**;
6. the **analysis scripts**, which should read the archived export files directly;
7. for agent–agent runs, the **run files** and the result directories.

With the packages and the source code, the game can be run again on a future host as long as that host supports the packages' version of the Parlando interface; with the source code, it can be rebuilt for a newer version of Parlando. The store itself contains more than the archive, including Prolific identifiers and consent records, and is subject to the study's retention period rather than to archiving for reproducibility.

After archiving, **Complete** the experiments, and **Archive** them in the dashboard to remove them from the default list.

## Agent–agent runs

The result directory of an [agent–agent run](../agents/evaluate-agents-without-participants.md) records the run file, the digest of the game component, and for each session the seed, both agents with their settings fingerprints, and the outcome. Archive the result directory together with the run file and the agents' code. Remote agents are identified only by their settings, so record their code versions in their settings or alongside the results.
