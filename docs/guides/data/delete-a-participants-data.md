# Delete a participant's data

Participants may withdraw their consent, and data-protection rules may require that data be deleted after a retention period. Parlando supports the deletion of a participant's data from the dashboard. It does not delete anything automatically. This guide describes what a deletion removes and what it cannot reach.

## The unit of deletion

In a two-player game, a participant's contributions cannot be separated from the session in which they were made: the partner's messages respond to them, and the game state depends on both players' actions. Deleting a participant therefore deletes **every session in which the participant took part**, including everything that the partner contributed to those sessions. The partner's other sessions are not affected.

A deletion removes, for the participant and the affected sessions:

- the participant record, with its pseudonym, role assignments, outcomes, and Prolific identifiers;
- consent declarations;
- all messages, transcripts, actions, rejected actions, and game states;
- agent decisions and log lines;
- operational events of the sessions.

The deletion is physical: the data are removed from the database, not marked as deleted. It cannot be undone except by restoring a backup.

## Procedure

1. Find the participant. If they contacted you through Prolific, search the experiment's **Sessions** tab by the last characters of their Prolific participant ID. Otherwise, use the pseudonym or the session.
2. In the session view, each human participant's card has a delete button. Choose it to see a preview of what will be deleted: the participant and the sessions that will be removed with them.
3. Confirm the deletion.

A participant whose session is still running cannot be deleted. Wait until the session has ended.

Agents have no delete button; they are removed together with the sessions they took part in.

## What a deletion does not reach

The deletion affects only the host's database. It does not reach:

- **backups** of the store made before the deletion;
- **exports** downloaded before the deletion, and anything derived from them;
- **Prolific**, which keeps its own record of the submission;
- **external services** that processed the participant's data, such as Speechmatics, according to their own retention rules.

The institution must define how each of these is handled, for example by documenting which exports contain the participant and how long backups are kept. A practical consequence is that withdrawal is easiest to honor before the data have been exported; the participant information should state until when withdrawal is possible.

## Identifying a participant later

The pseudonyms in the export are specific to the experiment and are not linked to any external identity in the export. After the Prolific identifiers have been deleted, or if none were collected, a participant can no longer be found by who they are, and a request for deletion can only be honored if the participant can name their session in another way. Whether this is acceptable depends on the study's data-protection concept.
