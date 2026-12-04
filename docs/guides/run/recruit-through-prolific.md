# Recruit participants through Prolific

[Prolific](https://www.prolific.com) is a platform for recruiting paid research participants. Parlando can be used as the external study of a Prolific study: participants follow a link from Prolific to the experiment, Parlando verifies who they are, pairs them, and at the end sends each participant back to Prolific with a completion code that reflects what happened in their session. Prolific then processes the submissions and payments. Parlando never pays participants and never approves or rejects submissions itself.

This guide describes how to link an experiment to a Prolific study and how participant outcomes map to Prolific completion paths.

## The mental model

In a two-player game, one Parlando session contains two Prolific submissions. Both participants belong to the same Prolific study, but each has their own Prolific participant ID and submission. Parlando records an outcome for each participant separately, because the two can differ: if one participant leaves during the game, the other's outcome is *partner left*, and the leaver's is *participation ended before completion*.

Parlando distinguishes nine outcomes and maps them onto six completion paths that you create in Prolific:

| Parlando outcome | Meaning | Completion path | Prolific action |
| --- | --- | --- | --- |
| `completed` | The game was completed | Completed | Approve automatically |
| `partner_left` | The participant stayed, but the partner left or did not reconnect | Partner left | Approve automatically |
| `partner_unavailable` | No partner arrived before the waiting timeout | Game did not start | Request return |
| `left_waiting_room` | The participant left before the game began | Game did not start | Request return |
| `left_game` | The participant left during the game | Participation ended before completion | Request return |
| `connection_lost` | The participant disconnected and did not return in time | Game did not start, or Participation ended before completion if the game had begun | Request return |
| `idle_limit_reached` | The game produced no action or message before the idle timeout | Participation ended before completion | Request return |
| `technical_failure` | Parlando could not continue the session | Technical failure | Approve automatically |
| `lifetime_limit_reached` | The session reached its maximum lifetime | Technical failure | Approve automatically |

A participant who declines consent is sent to Prolific's built-in **No consent** path, and Parlando creates no record of them.

![The participant lifecycle from Prolific launch to the final state, and the completion path that each way of ending leads to.](../../images/diagrams/prolific-completion-state-paths.svg)

The actions in the last column are what Parlando requires, and it checks them. Participants who waited in vain are asked to return their submission rather than being screened out, so that their submission remains visible and you can compensate their waiting time in Prolific according to your study's policy. The session detail in the dashboard shows each participant's exact waiting time for this purpose.

## Prerequisites

- The host must be reachable under a public HTTPS address, and `parlando serve` must have been started with that address as `--public-url`.
- A Prolific API token, entered under **Game settings → Provider secrets** in the game's dashboard. The token is stored on the host and never shown again or sent to browsers. Parlando uses it to read the linked study and to verify participants' submissions.

## Link an experiment to a study

1. Create the experiment in Parlando and leave it inactive. In its **Configuration**, under **Prolific study and completion paths**, copy the **URL for Prolific study setup**. It contains Prolific's placeholders for the participant, study, and session IDs.
2. In Prolific, create a study with this URL as the external study URL. Choose to record Prolific IDs through URL parameters, and enable **Secure external URL** if your workspace offers it.
3. In Prolific, under **Data collection → Completion paths**, create five completion paths with the actions in the table above (Completed, Partner left, Game did not start, Participation ended before completion, Technical failure). Use **Custom** where Prolific has no matching preset. Keep Prolific's built-in **No consent** path with **Request return**. Do not use a screen-out action for *Game did not start*.
4. Back in Parlando, select **Enable Prolific intake**, enter the **Linked Prolific study ID** (the part of the Prolific study URL immediately after `/studies/`), and copy the six completion codes into the corresponding fields.
5. Choose **Save new revision**.

![The Prolific section of an experiment's configuration, with the setup URL, the study ID, and the six completion codes.](../../images/screenshots/configuration-prolific.png)

When the configuration is saved, Parlando retrieves the study from Prolific and checks that its external URL is exactly the setup URL, that the six codes exist with the required actions, and that Prolific's estimated completion time and maximum time are compatible with the experiment's session limits. The revision is saved even if a check fails, so that it can be corrected, but intake through Prolific cannot be opened until all checks pass. The start menu shows the remaining problems.

Prolific's maximum time should cover the waiting timeout plus the maximum session lifetime, and the estimated time should cover the expected waiting and playing time.

## Test and open intake

With Prolific enabled, the start menu offers three ways to run the experiment:

- **Local preview** admits anyone with the URL and does not contact Prolific. Use it to check the task and the consent screens.
- **Test through Prolific** admits only verified Prolific participants, but marks the sessions as testing; they are excluded from the corpus export. Use it with Prolific's preview or a small pilot study to verify the complete handoff.
- **Official intake** admits verified Prolific participants for data collection.

Test with two real submissions and check at least one outcome other than *completed*, for example by letting one participant leave during the game, so that both completion links are verified. Open official intake before publishing the Prolific study.

## Verification of participants

With **Secure external URL**, Prolific adds a signed token to each participant's link, and Parlando verifies its signature, expiry, study, and participant before admitting them. Without it, Parlando retrieves the claimed submission from the Prolific API and checks that the participant and study match. In both cases, participants cannot enter by editing the URL parameters. After admission, the browser removes the identifiers from the visible address.

## During data collection

The experiment's **Sessions** tab can search sessions by the last characters of a Prolific participant ID, which helps when a participant contacts you. The session detail shows both participants' Prolific IDs, their outcomes and completion paths, the waiting time, and who disconnected or left.

Monitor the submissions in Prolific alongside the sessions in Parlando. The Parlando outcome is the record of what happened in the task; Prolific remains the authority for the processing of submissions and for payments.

Prolific IDs are stored on the host but are not part of the corpus export.
