# Consent and data-protection documentation

Parlando does not decide whether, or on what legal basis, a study may collect data; that is the responsibility of the researcher and the institution. What Parlando provides is the means to carry out and document those decisions: it presents the participant information and consent items before the game, records each participant's consent declarations, stores only defined categories of data, and generates a record of how an experiment processes data. This guide describes these mechanisms and the templates that accompany them.

## Participant information and consent items

The section **Participant access and consent** of an experiment's configuration determines what participants see before they enter the waiting room.

![The Participant access and consent section of the configuration, with the consent-template selector.](../../images/screenshots/configuration-consent.png)

- **Enable direct participant access** allows participants to enter through the experiment's URL. Experiments that recruit only through Prolific may leave it enabled; Prolific participants are identified by their URL parameters.
- **Participant-information URL** and **Participant-information version** name the document that informs participants about the study and its data processing. The participant page links to the document, and the version is recorded with each consent declaration. URL and version must be given together.
- **Consent items** are the statements participants must accept. Each has an ID, a title, a text, and a flag that marks it as required. A participant who declines a required item is not admitted, and no participant record is created; with Prolific, the participant is sent to the *no consent* completion path.

![The consent page as a participant sees it.](../../images/screenshots/consent-page.png)

Parlando records each accepted item together with a hash of the exact text that was shown. If the wording of an item changes, the recorded declarations still identify what each participant agreed to. A changed consent procedure is nonetheless best run as a new experiment, so that each experiment has one procedure.

## Templates

Parlando includes templates in English, which assume that consent is the legal basis of processing:

- [Participant information and privacy notice](../../privacy/participant-information-v1.0.md), a template for the document that participants read. Replace every placeholder, have it approved locally, and publish it at a stable URL.
- [Consent items](../../privacy/consent-items-v1.0.yaml), the matching consent items in configuration form.

The same items can be added in the configuration form with **Consent template** and **Add template**:

| Template | Content |
| --- | --- |
| Eligibility and study information | Age of at least 18 and acknowledgement of the participant information |
| Voluntary participation and research data | Consent to processing of identifiers, actions, timing, results, and messages or transcripts by the institution named under **Game settings** |
| Communication and privacy rules | An undertaking to discuss only the task and not to disclose personal or sensitive information |
| Live voice and transcription | Consent to the transmission of live audio to the partner and, if enabled, to Speechmatics; needed only in speech experiments |

The templates are starting points. Review every statement for the study at hand, and replace the research-data item if your institution relies on a legal basis other than consent.

For an institutional data-protection assessment of a self-hosted installation, the repository also contains German-language material: a [platform assessment template](../../privacy/datenschutz-pruefvorlage.md) and a [description of the technical privacy functions](../../privacy/datenschutz-funktionen.md).

## What Parlando stores

The store contains, for each experiment:

- participants with their experiment-scoped pseudonyms, roles, and outcomes, and, for Prolific participants, their Prolific IDs;
- consent declarations with the participant-information version and the hash of each accepted text;
- accepted actions with each role's observation and the game's metadata, and bounded records of rejected actions;
- typed messages and final speech transcripts with word timings, and agents' messages;
- agent decisions, errors, and log lines;
- session lifecycle events and timing.

Parlando does **not** store microphone or synthesized audio, browser device information, or the content of rejected actions beyond their size and a hash. It does not encrypt individual fields; protection of the disk and of backups is the responsibility of whoever operates the host.

The corpus export contains a defined subset of these data: pseudonyms, actions, messages, transcripts, outcomes, and timing. Prolific IDs, consent declarations, and operational events are not exported. Participant-authored text can nevertheless identify a person, so review messages and transcripts before sharing a corpus; see [Export and analyze the corpus](../data/export-and-analyze-the-corpus.md).

## The data-processing record

The **Privacy** tab of each experiment generates a record of how that experiment processes data, derived from its current configuration: where data are stored, who can access them, which categories are retained, which external services receive data, what the export contains, and how deletion works. It can be downloaded as Markdown, for the study documentation, or as JSON.

![The Privacy tab of an experiment, showing the generated data-processing record.](../../images/screenshots/privacy-record.png)

The record documents the technical behavior of the platform. It does not contain what software cannot know: the controller, the legal basis, the agreements with service providers, the retention period, and the approval of the study. These must be added by the institution.

## External processors

In a typed human–human experiment, no data leave the host. Data are sent to external services only when the experiment uses them:

| Service | Receives | When |
| --- | --- | --- |
| Speechmatics | Participants' live microphone audio | Speech mode with speech recognition |
| ElevenLabs | The text of agents' messages | Speech mode with text to speech |
| Prolific | Nothing from the session; Parlando reads study and submission data from Prolific | Prolific recruitment |
| A remote agent | Its role's views and the participant's messages | Human–agent experiments with a remote agent |
| A language-model provider | Whatever the agent includes in its prompts | Agents that call such a provider |

The participant information must name every processor that applies. A remote agent is operated by the researcher, but if it forwards participants' messages to a third-party model provider, that provider is a processor too.

## Retention and deletion

Parlando never deletes data on its own. When the retention period ends, or when a participant withdraws, an experimenter deletes the data in the dashboard; see [Delete a participant's data](../data/delete-a-participants-data.md). Copies in backups and in exports already made must be handled separately.
