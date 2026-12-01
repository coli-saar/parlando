---
id: "DE"
title: "Germany"
description: "Germany-hosted research: GDPR disclosures with German browser-storage and research-law guidance. Confirm the institution’s applicable federal or state law."
order: 2
---

Selected template: Germany
Last reviewed: {{DATE_LAST_REVIEWED}}

### Study operator and public contact details

- Institution: {{your institution}}
- Study contact: {{your name}}, Researcher
- Email: {{your email}}

### Study data handling

We collect dialogue and game data from a collaborative two-player game to study communication and human–AI interaction and evaluate AI chatbots. Your partner may be another participant or an AI chatbot. The study is intended for participants aged 18 or older.

The informed consent form describes the following data collection:

- Personal data: your Prolific ID or other recruitment identifier and live microphone audio.
- Other research data: game interaction data (including click actions and time between actions), achieved scores, study-specific identifiers, and transcripts of sent messages.

These data come from your participation, microphone input, recruitment information, and records generated during the game. “Other research data” does not mean anonymous data: research records remain linked to your recruitment identifier during the study, and message content may itself contain identifying information.

Parlando does not write participant IP addresses to its research database or corpus exports. The hosting infrastructure does not retain access logs containing participant IP addresses. Parlando records operational study events, such as connection changes, as described above.

### Controller and privacy contact

Study enquiries can be directed to {{your name}} at {{your institution}}, {{your email}}.
{{LEGAL_CONTROLLER_NAME_ADDRESS_EMAIL_AND_DPO_OR_REPRESENTATIVE_IF_APPLICABLE}}

### Collection and use

- Your recruitment identifier is used for recruitment verification, participation and payment administration, and locating records for access, correction, deletion, or withdrawal requests.
- As described in the informed consent, this study uses live voice communication and Speechmatics transcription. Parlando relays live microphone audio to your partner and sends audio to the configured Speechmatics service and stores final transcripts and speech timing; interim recognition hypotheses are not stored. Parlando does not store raw microphone audio. The study uses Speechmatics’ European real-time endpoint with model-training sharing disabled. Speechmatics processes audio in memory, returns transcripts and discards them without retaining audio or transcript content. Parlando retains the returned final transcripts as research data. See Speechmatics’ [data-handling documentation](https://docs.speechmatics.com/administration/security-and-compliance) and [training opt-in explanation](https://www.speechmatics.com/pricing).
- Game interaction data and achieved scores are stored as collected for the research described above. Study-specific identifiers and message transcripts are retained during the study, until {{end date}}, and then included in the conductor’s anonymization process. This includes removing recruitment links and reviewing and removing identifying content before scientific reuse and publication.
- When your partner is an AI agent, it receives transcribed text rather than your microphone audio. When synthesized speech is enabled, Parlando sends the agent’s message text to its configured ElevenLabs text-to-speech service. Generated audio is relayed for playback and is not stored by Parlando; message text and speech timing can be retained. The AI agent runs locally on the institute’s infrastructure in Germany; no external AI inference provider receives study data. Speechmatics transcription and ElevenLabs speech synthesis remain separate external services as described in this notice.

After a two-person game completes normally, live voice may remain open for up to one minute. Speech during this final minute is not transcribed or stored by Parlando. Participants can mute their microphone or end voice chat immediately.

Parlando records configured consent declarations, including acceptance, declaration time and a fingerprint of the presented text; the text is retained in the versioned experiment configuration. Session records can include game actions, messages, game states, timing and connection or service-status events. Participation is voluntary. You may decline or stop without giving a reason. The participation requirements and consequences of declining are described under “Further information” below.

### Storage, retention and disclosure

#### Hosting, access and protection

{{institute}} hosts the Parlando server ({{server}}) in Germany. During the study, research records are stored in pseudonymized form in its SQLite database under the institute’s research-data guidelines. Access to the stored research records is restricted to the study conductor and authorized technical administrators of {{institute}} for study administration and server operation. Participants use their own live sessions; partner and external-service access is limited to the processing described in the informed consent and this notice.

The webserver uses HTTPS to protect data in transit and access controls to restrict administrative access. The server and its research database are not backed up. Parlando does not provide built-in database encryption. {{TODO: Confirm and describe the deployment’s encryption or other protection of the stored database before publication.}} Germany is the hosting location for Parlando-managed data; external service providers and the published dataset have the separate arrangements described below. The study team completes payment administration and resolves administrative matters before the study ends ({{end date}}). There is no separate retention period for identifiable payment, consent or other administrative records held by the study team; these are deleted by the end of the study. External providers’ own record-retention arrangements are described separately.

#### Anonymization and handling of requests

The recruitment identifier is kept separately from normal research and corpus exports and is scheduled for deletion when the study ends ({{end date}}). After that date, the study conductor anonymizes the research data by removing recruitment links and reviewing and removing identifying content. Once anonymization is complete, individual contributions can no longer be located by identity. The study conductor is responsible for carrying out this schedule: Parlando does not automatically delete completed research sessions after a fixed period or anonymize them when the study end date is reached. Its participant-deletion operation removes the participant and all shared sessions involving them, including the other partner’s contributions to those sessions. Deletion is blocked while an affected session is unfinished. Before anonymization, the study conductor resolves outstanding requests concerning identifiable research contributions. Anonymization includes removing recruitment links and reviewing and removing identifying content in all working copies and exports under the study team’s control. If recipients hold identifiable copies, the conductor instructs them to apply the corresponding corrections or deletions; Parlando’s deletion operation does not update those copies automatically. Only the verified anonymized dataset is published. There are no server or research-database backups to expire or restore. The study team does not retain identifiable administrative records under a separate post-study schedule.

Only after anonymization has been completed and verified will the research dataset be made publicly available at {{data platform}} under {{license}} for further scientific use.

The informed consent describes live voice communication and Speechmatics transcription as part of this study. Recipients during participation include your interaction partner, the study conductor and authorized administrators, and Speechmatics for transcription. If your partner is an AI agent, the locally operated AI agent receives transcribed text rather than microphone audio; ElevenLabs receives the agent’s text when synthesized speech is used. Prolific handles recruitment and payment for participants recruited through that platform. These partner-dependent services are described in the consent; they are not presented as separate participant opt-ins. External-provider arrangements are described under “Legal basis and international transfers” below.

### Cookies and similar technologies

Parlando's participant client does not set cookies. It uses browser session storage (`parlando.participant.<server URL>`) to hold an authentication credential so that you can reload the page or reconnect in the same tab without losing access to your study session. This storage is scoped to the tab and normally ends when the tab is closed; browser session-restoration features may retain it. Clearing it can prevent you from reconnecting to the same participation session. If browser storage is unavailable, the credential remains in memory for the current page only.

For signed-in study administrators, Parlando uses first-party authentication cookies. The hosting dashboard cookie (`parlando_host` or `__Host-parlando_host`, possibly with a port-specific suffix) expires after 12 hours. The experiment administration cookie (`parlando_admin`), where that sign-in interface is used, expires after 30 days; its server-side session also expires after seven days of inactivity. Signing out clears the corresponding cookie and revokes that session. These cookies support administrator access, not participant tracking.

If the study uses the Counterweight Hotel game, it also stores display preferences (reduced motion, lift animation and viewing angle) in local storage under `counterweight-hotel.view`. These preferences have no application-set expiry and remain until browser site data is cleared. Clearing them resets the display preferences.

You can clear or block cookies and browser storage using your browser's site-data settings. Blocking or clearing authentication storage may interrupt sign-in or reconnection. Parlando itself does not include advertising or analytics cookies. Additional games, embedded services or hosting components may have their own storage behavior; the study operator must describe any such additions in this notice before deployment.

#### German rules for browser storage

Under [§ 25 TDDDG](https://www.gesetze-im-internet.de/ttdsg/__25.html), storing or accessing information on a participant’s device generally requires consent, unless a statutory exception applies. The participant credential and administrator authentication cookies described above serve the requested session and sign-in functions. Where strictly necessary to provide those expressly requested functions, their storage relies on § 25(2)(2) TDDDG. This device-storage rule is separate from the GDPR basis for processing personal data.

TODO before publication: Check any game-specific local storage, including persistent display preferences, against the strict-necessity requirement. Storage that does not qualify must be disabled until valid consent is obtained. Selecting this notice does not implement a consent mechanism or change game storage behavior.

### Legal basis and international transfers

#### Legal basis for processing personal data

We process your personal data to collect, transcribe and annotate dialogue and game-interaction data for the scientific research described in the informed consent. The proposed legal basis for this research processing is your consent under [Article 6(1)(a) GDPR](https://eur-lex.europa.eu/eli/reg/2016/679/oj/eng/).

Consent is voluntary. You can withdraw it at any time by contacting {{study contact email}}, without giving a reason. Withdrawal does not affect the lawfulness of processing before withdrawal. We stop consent-based processing of your identifiable research data following withdrawal. Once the research data have been genuinely anonymized, we can no longer identify or remove your individual contributions.

For processing necessary to administer the agreed participation payment, the proposed basis is performance of the participation agreement under Article 6(1)(b) GDPR. This covers necessary payment administration, not research analysis. Consent evidence is processed to demonstrate consent under Article 7(1), with Article 6(1)(c) as the proposed basis for that compliance purpose.

TODO for the institute before publication: Confirm that these proposed bases apply to the study’s actual consent process, payment agreement and consent records, then finalize this wording. If special-category personal data are processed, establish the applicable Article 9 condition before collection; this template does not supply one merely because the purpose is scientific research.

#### German research-law context

The GDPR applies alongside relevant German legislation. Which additional rules apply depends on the responsible institution: the [Federal Data Protection Act (BDSG)](https://www.gesetze-im-internet.de/englisch_bdsg/englisch_bdsg.html) has a defined scope, and state institutions may instead be subject to relevant state data-protection and higher-education law. Hosting a server in Germany does not by itself establish the institution’s legal basis.

This draft retains the proposed consent-based research approach above. It does not claim a general research exemption. Where applicable, [§ 27 BDSG](https://www.gesetze-im-internet.de/bdsg_2018/__27.html) provides a conditional route for scientific processing of special-category data and requires safeguards; it is not blanket permission for all research processing. No restriction of participant rights under that provision is assumed here.

{{TODO: Confirm any federal or state provisions applicable to the responsible institute; if the consent-based approach above is used, do not add an unrelated research-law basis.}}

#### International transfers

Speechmatics (Cantab Research Limited, UK) processes customer data on the institution’s instructions under a data-processing agreement. This study uses the [European regional endpoint](https://docs.speechmatics.com/get-started/authentication), rather than global routing. The endpoint identifies a European processing region, not a specific German hosting location.

Speechmatics’ [privacy policy, sections 6–7](https://www.speechmatics.com/legal/privacy-policy) permits overseas processing and support access, including from the UK, US, Serbia and Mexico. It describes safeguards such as EU Standard Contractual Clauses and the UK transfer addendum where applicable. You may contact {{study contact email}} for information about the applicable safeguards and how to obtain a copy. The no-retention description above concerns audio and transcript content, not all account, usage or support records. Speechmatics’ published [Terms of Service, section 7](https://www.speechmatics.com/legal/terms-of-service), describe processing on customer instructions, confidentiality, security measures, assistance with data-subject requests and subcontractor obligations. Section 10.4 makes model-training use subject to workspace opt-in; this study keeps that option disabled. These published provisions describe the standard framework, but do not identify the agreement and transfer documents accepted by {{institute}} for its account.

{{TODO: Confirm the Speechmatics agreement/version accepted by the institute and the transfer safeguards applicable to that account.}}
{{TODO: Confirm processing locations, retention, further use, contractual arrangements and applicable transfer safeguards for ElevenLabs and Prolific, where used; identify any additional recipients.}}

### Your rights

Where applicable, you may request access, rectification, erasure, restriction, portability and object to processing. Where processing relies on consent, you may withdraw it without affecting the lawfulness of earlier processing. You may complain to a competent supervisory authority.
To request access, correction, deletion, or withdrawal of consent, email {{study contact email}} with the study name, your study-specific participant ID or recruitment identifier, and {{the action to take}}. You do not need to give a reason for withdrawing consent. The informed consent form includes an email template.

Please submit requests concerning research contributions before the planned anonymization at the end of the study ({{end date}}). After completed anonymization, we cannot locate contributions by identity. You can still contact us about any identifiable records that remain.
For participants recruited through Prolific, recruitment verification is handled through Prolific. For requests concerning study data, the study conductor matches the supplied participant identifier to the study record and, where needed, confirms the request through the participant’s Prolific account.

For questions or concerns about how your personal data are handled, contact {{institute}} at {{email}}. This is the study’s internal contact, not an independent supervisory authority.

You have the right to lodge a complaint with a data-protection supervisory authority, particularly in the EU/EEA country where you normally live, work, or where the alleged infringement occurred. Contact details are available in the [official directory of supervisory authorities](https://www.edpb.europa.eu/contact/file-a-complaint_en). You do not need to contact the study team first. For a German institution, responsibility depends on its location and legal status; it is not determined solely by the server’s location. The [Germany entry in the official authority directory](https://www.edpb.europa.eu/contact/file-a-complaint_en) explains the division between federal and state authorities. The institute’s own data-protection officer is a separate internal contact.

### Further information

The study described in the informed consent uses speech as its primary means of communication and collects dialogue and game-interaction data as part of the research task. Taking part therefore involves the described microphone, transcript and gameplay processing. For participation through Prolific, the recruitment identifier supports verification and payment administration as well as locating records for your requests. These are requirements of the described study workflow; the consent template does not identify a legal obligation to provide these data.

You may decline to start or stop participating at any time. If you do not start, you will not receive compensation. You can mute your microphone or close the study tab to leave voice chat; muting stops transmission of your audio but does not itself end the interaction. For compensation questions after stopping, contact {{study contact email}}. The informed consent describes compensation of {{payment}}, payment through Prolific, and review of verification failures or technical problems. The informed consent does not describe separate optional data collection or an alternative participation route without voice and transcription.
The study evaluates AI chatbots in collaborative games, and your partner may be an AI chatbot. According to the informed consent, an unsuccessful human-verification check does not automatically mean rejection or loss of payment: the study team reviews the result and your explanation and refers uncertain authenticity cases to Prolific Support. The study does not conduct profiling or make solely automated decisions that produce legal or similarly significant effects on participants. AI agents are used only as interaction partners for scientific research.

### Official sources

https://eur-lex.europa.eu/eli/reg/2016/679

https://www.gesetze-im-internet.de/ttdsg/__25.html
https://www.gesetze-im-internet.de/bdsg_2018/__27.html
https://www.gesetze-im-internet.de/englisch_bdsg/englisch_bdsg.html
