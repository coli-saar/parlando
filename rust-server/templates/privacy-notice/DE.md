---
id: "DE"
title: "Germany"
description: "Saarland University research hosted in Germany: GDPR disclosures with German browser-storage rules and the Saarland Data Protection Act."
order: 2
---

Selected template: Germany
Last updated: {{DATE_LAST_UPDATED}}

### Study operator and public contact details

- Study contact person:

    > {{your name}}
    > Occupation: Researcher
    > {{your institution}}
    > {{your email}}

### Study data handling

We collect dialogue and game data from a collaborative two-player game to study communication and human–AI interaction and evaluate AI chatbots. Your partner may be another participant or an AI chatbot. If you are matched with an AI chatbot, you will be informed of this explicitly. The study is intended for participants aged 18 or older.

The informed consent form describes the following data collection:

- Personal data: your Prolific ID, the Prolific payment data needed to handle your payment, and live microphone audio.
- Other research data: game interaction data (including click actions and time between actions), achieved scores, study-specific identifiers, and transcripts of sent messages.

These data come from your participation, microphone input, Prolific, and records generated during the game. “Other research data” does not mean anonymous data: research records remain linked to your Prolific ID during the study, and message content may itself contain identifying information.

:::institute
Parlando does not write participant IP addresses to its research database or corpus exports. The hosting infrastructure does not retain access logs containing participant IP addresses. Parlando records operational study events, such as connection changes, as described above.
:::
:::railway
Parlando does not write participant IP addresses to its research database or corpus exports. The hosting provider Railway records the IP address of each request in its HTTP logs and keeps these logs for {{Railway log retention}}. Parlando records operational study events, such as connection changes, as described above.
:::

### Controller and privacy contact

Study enquiries can be directed to {{your name}} at {{your institution}}, {{your email}}.

- Controller:

    > Universität des Saarlandes
    > (Saarland University)
    > Campus
    > 66123 Saarbrücken
    > Germany
    > Email: info@uni-saarland.de
    > Telephone: +49 681 302-0

- Data protection officer:

    > Behördlicher Datenschutzbeauftragter der Universität des Saarlandes
    > (official data protection officer of Saarland University)
    > Postfach 15 11 50
    > 66041 Saarbrücken
    > Germany
    > Email: datenschutz@uni-saarland.de
    > Telephone: +49 681 302-2813

### Collection and use

- Your Prolific ID is used for recruitment verification, participation and payment administration, and locating records for access, correction, deletion, or withdrawal requests.
- Prolific payment data: your Prolific study and submission IDs, the completion code and outcome shown to you, the time it was shown and the completion link opened, and your submission status on Prolific are needed to handle your payment on Prolific. They are deleted once your payment has been handled, at the latest by the end of the study ({{end date}}).
- As described in the informed consent, this study uses live voice communication and Speechmatics transcription. Parlando relays live microphone audio to your partner and sends audio to the configured Speechmatics service and stores final transcripts and speech timing; interim recognition hypotheses are not stored. Parlando does not store raw microphone audio. The study uses Speechmatics’ European real-time endpoint with model-training sharing disabled. Speechmatics processes audio in memory, returns transcripts and discards them without retaining audio or transcript content. Parlando retains the returned final transcripts as research data. See Speechmatics’ [data-handling documentation](https://docs.speechmatics.com/administration/security-and-compliance) and [training opt-in explanation](https://www.speechmatics.com/pricing).
- Game interaction data and achieved scores are stored as collected for the research described above. Study-specific identifiers and message transcripts are retained during the study, until {{end date}}, and then included in the conductor’s anonymization process. This includes removing links to Prolific IDs and reviewing and removing identifying content before scientific reuse and publication.
:::institute
- When your partner is an AI agent, it receives transcribed text rather than your microphone audio. When synthesized speech is enabled, Parlando sends the agent’s message text to its configured ElevenLabs text-to-speech service. Generated audio is relayed for playback and is not stored by Parlando; message text and speech timing can be retained. The AI agent runs locally on the institute’s infrastructure in Germany; no external AI inference provider receives study data. Speechmatics transcription and ElevenLabs speech synthesis remain separate external services as described in this notice.
:::
:::railway
- When your partner is an AI agent, it receives transcribed text rather than your microphone audio. When synthesized speech is enabled, Parlando sends the agent’s message text to its configured ElevenLabs text-to-speech service. Generated audio is relayed for playback and is not stored by Parlando; message text and speech timing can be retained. The AI agent runs inside the Parlando server hosted by Railway; no external AI inference provider receives study data. Speechmatics transcription and ElevenLabs speech synthesis remain separate external services as described in this notice.
:::

After a two-person game completes normally, live voice may remain open for up to one minute. Speech during this final minute is not transcribed or stored by Parlando. Participants can mute their microphone or end voice chat immediately.

Parlando records configured consent declarations, including acceptance, declaration time and a fingerprint of the presented text; the text is retained in the versioned experiment configuration. Your consent declarations are deleted together with your Prolific ID by the end of the study; no proof of your individual consent is kept after anonymization. Session records can include game actions, messages, game states, timing and connection or service-status events. Participation is voluntary. You may decline or stop without giving a reason. The participation requirements and consequences of declining are described under “Further information” below.

### Storage, retention and disclosure

#### Hosting, access and protection

:::institute
{{institute}} hosts the Parlando server ({{server}}) in Germany. During the study, research records are stored in pseudonymized form in its SQLite database under the institute’s research-data guidelines. Access to the stored research records is restricted to the study conductor and authorized technical administrators of {{institute}} for study administration and server operation. Participants use their own live sessions; partner and external-service access is limited to the processing described in the informed consent and this notice.
:::
:::railway
The Parlando server ({{server}}) runs on Railway, a cloud hosting service of Railway Corporation (United States), in the Railway region {{Railway region}}. Railway acts as a processor under a data processing agreement with Saarland University. During the study, research records are stored in pseudonymized form in an SQLite database on a storage volume in that region, under the institute’s research-data guidelines. Access to the stored research records is restricted to the study conductor and authorized technical administrators of {{institute}} for study administration and server operation; Railway and its infrastructure provider (Google Cloud Platform) process the data only as processors to operate the service. Participants use their own live sessions; partner and external-service access is limited to the processing described in the informed consent and this notice.
:::

The webserver uses HTTPS to protect data in transit and access controls to restrict administrative access.
:::institute
The server and its research database are not backed up. Parlando does not provide built-in database encryption. Germany is the hosting location for Parlando-managed data; external service providers and the published dataset have the separate arrangements described below.
:::
:::railway
Railway encrypts stored data at rest. Railway backs up customer data as part of its service, and backups of the research database are kept for up to {{Railway backup retention}}. The stored data remain in the chosen Railway region; Railway’s own operations are primarily based in the United States (see “International transfers” below). External service providers and the published dataset have the separate arrangements described below.
:::
The study team completes payment administration and resolves administrative matters before the study ends ({{end date}}). There is no separate retention period for identifiable payment, consent or other administrative records held by the study team; these are deleted by the end of the study. External providers’ own record-retention arrangements are described separately.

#### Anonymization and handling of requests

Your Prolific ID is kept separately from normal research and corpus exports and is scheduled for deletion when the study ends ({{end date}}). After that date, the study conductor anonymizes the research data by removing links to Prolific IDs and reviewing and removing identifying content. Once anonymization is complete, no link to you remains: individual records can no longer be accessed, corrected or deleted, and only the anonymized dataset as a whole remains accessible. The study conductor is responsible for carrying out this schedule: Parlando does not automatically delete completed research sessions after a fixed period or anonymize them when the study end date is reached. Its participant-deletion operation removes the participant and all shared sessions involving them, including the other partner’s contributions to those sessions. Deletion is blocked while an affected session is unfinished. Before anonymization, the study conductor resolves outstanding requests concerning identifiable research contributions. Anonymization includes removing links to Prolific IDs and reviewing and removing identifying content in all working copies and exports under the study team’s control. If recipients hold identifiable copies, the conductor instructs them to apply the corresponding corrections or deletions; Parlando’s deletion operation does not update those copies automatically. Only the verified anonymized dataset is published. The study team does not retain identifiable administrative records under a separate post-study schedule.
:::institute
There are no server or research-database backups to expire or restore.
:::
:::railway
Copies of the research data in Railway backups are removed when those backups expire, at the latest {{Railway backup retention}} after anonymization or deletion.
:::

Only after anonymization has been completed and verified will the research dataset be made publicly available at {{data platform}} under {{license}} for further scientific use.

:::institute
The informed consent describes live voice communication and Speechmatics transcription as part of this study. Recipients during participation include your interaction partner, the study conductor and authorized administrators, and Speechmatics for transcription. If your partner is an AI agent, the locally operated AI agent receives transcribed text rather than microphone audio; ElevenLabs receives the agent’s text when synthesized speech is used. Prolific handles recruitment and payment. These partner-dependent services are described in the consent; they are not presented as separate participant opt-ins. External-provider arrangements are described under “Legal basis and international transfers” below.
:::
:::railway
The informed consent describes live voice communication and Speechmatics transcription as part of this study. Recipients during participation include your interaction partner, the study conductor and authorized administrators, Railway as hosting provider, and Speechmatics for transcription. If your partner is an AI agent, the AI agent running on the Parlando server receives transcribed text rather than microphone audio; ElevenLabs receives the agent’s text when synthesized speech is used. Prolific handles recruitment and payment. These partner-dependent services are described in the consent; they are not presented as separate participant opt-ins. External-provider arrangements are described under “Legal basis and international transfers” below.
:::

### Cookies and similar technologies

Parlando's participant client does not set cookies. It uses browser session storage (`parlando.participant.<server URL>`) to hold an authentication credential so that you can reload the page or reconnect in the same tab without losing access to your study session. This storage is scoped to the tab and normally ends when the tab is closed; browser session-restoration features may retain it. Clearing it can prevent you from reconnecting to the same participation session. If browser storage is unavailable, the credential remains in memory for the current page only.

For signed-in study administrators, Parlando uses first-party authentication cookies. The hosting dashboard cookie (`parlando_host` or `__Host-parlando_host`, possibly with a port-specific suffix) expires after 12 hours. The experiment administration cookie (`parlando_admin`), where that sign-in interface is used, expires after 30 days; its server-side session also expires after seven days of inactivity. Signing out clears the corresponding cookie and revokes that session. These cookies support administrator access, not participant tracking.

If the study uses the Counterweight Hotel game, it also stores display preferences (reduced motion, lift animation and viewing angle) in local storage under `counterweight-hotel.view`. These preferences have no application-set expiry and remain until browser site data is cleared. Clearing them resets the display preferences. If the study uses the Night Freight game, it stores whether game sound is switched on or off in local storage under `night-freight.muted`. This setting has no application-set expiry and remains until browser site data is cleared; clearing it switches sound back on.

You can clear or block cookies and browser storage using your browser's site-data settings. Blocking or clearing authentication storage may interrupt sign-in or reconnection. Parlando itself does not include advertising or analytics cookies. Additional games, embedded services or hosting components may have their own storage behavior; the study operator must describe any such additions in this notice before deployment.

#### German rules for browser storage

Under [§ 25 TDDDG](https://www.gesetze-im-internet.de/ttdsg/__25.html), storing or accessing information on a participant’s device generally requires consent, unless a statutory exception applies. The participant credential and administrator authentication cookies described above serve the requested session and sign-in functions. Where strictly necessary to provide those expressly requested functions, their storage relies on § 25(2)(2) TDDDG. This device-storage rule is separate from the GDPR basis for processing personal data.

Note: Some games may store information in your browser’s local storage that is required solely for playing the game. This information is deleted when you finish the game.

### Legal basis and international transfers

#### Legal basis for processing personal data

We process your personal data to collect, transcribe and annotate dialogue and game-interaction data for the scientific research described in the informed consent. The legal basis for this research processing is your consent under [Article 6(1)(a) GDPR](https://eur-lex.europa.eu/eli/reg/2016/679/oj/eng/).

Consent is voluntary, but participation in the study is not possible without it. You can withdraw it at any time by contacting {{study contact email}}, without giving a reason. Withdrawal does not affect the lawfulness of processing before withdrawal. We stop consent-based processing of your identifiable research data following withdrawal. Once the research data have been genuinely anonymized, we can no longer identify or remove your individual contributions.

For processing necessary to administer the agreed participation payment, the legal basis is performance of the participation agreement under Article 6(1)(b) GDPR. This covers necessary payment administration, not research analysis. Consent evidence is processed to demonstrate consent under Article 7(1), with Article 6(1)(c) as the legal basis for that compliance purpose. This evidence is kept only until the end of the study ({{end date}}) and is deleted during anonymization; no proof of consent is retained afterwards.

The study does not ask for special categories of personal data, such as information about health, religious or political beliefs, or sexual orientation. Spoken or typed messages may nevertheless reveal such information. As described in the informed consent, anonymization is a manual review: before any reuse or publication, the study conductor reads the transcripts and messages, removes links to Prolific IDs, and removes or replaces identifying content, including any special-category information that participants disclose. Only the verified result of this review is published. Until that review, any special-category information you choose to mention is processed on the basis of your explicit consent under Article 9(2)(a) GDPR, which you give in the informed consent declaration and can withdraw in the same way as your other consent.

#### German data protection law

As a public body of the Saarland, Saarland University is subject to the GDPR and the Saarland Data Protection Act (Saarländisches Datenschutzgesetz, SDSG). This study relies on your consent as described above. It does not invoke a statutory research exemption to restrict your rights. The identification requirements in Article 11 GDPR are explained under “Your rights” below.

#### International transfers

Speechmatics (Cantab Research Limited, UK) processes customer data on the institution’s instructions under a data-processing agreement. This study uses the [European regional endpoint](https://docs.speechmatics.com/get-started/authentication), rather than global routing. The endpoint identifies a European processing region, not a specific German hosting location.

Speechmatics’ [privacy policy, sections 6–7](https://www.speechmatics.com/legal/privacy-policy) permits overseas processing and support access, including from the UK, US, Serbia and Mexico. It describes safeguards such as EU Standard Contractual Clauses and the UK transfer addendum where applicable. You may contact {{study contact email}} for information about the applicable safeguards and how to obtain a copy. The no-retention description above concerns audio and transcript content, not all account, usage or support records. Speechmatics’ published [Terms of Service, section 7](https://www.speechmatics.com/legal/terms-of-service), describe processing on customer instructions, confidentiality, security measures, assistance with data-subject requests and subcontractor obligations. [Section 10.4](https://www.speechmatics.com/legal/terms-of-service) makes model-training use subject to workspace opt-in; this study keeps that option disabled. These published provisions describe the standard framework, but do not identify the agreement and transfer documents accepted by {{institute}} for its account.

ElevenLabs (used only when the AI agent speaks with synthesized speech) receives only the text generated by the AI agent’s language model, which runs on the study server. It does not receive your microphone audio, transcripts of what you said, or your own messages, although the agent’s text can repeat or refer to what you said. ElevenLabs acts as a processor under its [data processing addendum](https://elevenlabs.io/dpa). By default ElevenLabs stores customer data in the United States and may process it in the US, the EU or Singapore. ElevenLabs keeps the agent’s text and the generated audio in its request history until they are deleted. The researcher deletes all of these ElevenLabs records at the latest by the end of the study ({{end date}}). After deletion, ElevenLabs retains them in its backups for at most 30 days and deletes them afterwards. The study’s ElevenLabs account has opted out of model training (the “Improve the models for everyone” setting is switched off), so ElevenLabs does not use the text sent for this study to train its models. For transfers to the United States, ElevenLabs states in its [privacy policy](https://elevenlabs.io/privacy-policy) that its U.S. entity is certified under the EU-U.S. Data Privacy Framework, and its data processing addendum incorporates the EU Standard Contractual Clauses.

Prolific is an independent controller for your Prolific account, screening and payment data under its own privacy notice, and is registered as a data controller with the UK Information Commissioner’s Office. Parlando sends no research data to Prolific. It reads your study and submission status from Prolific to verify your participation, and at the end returns you to Prolific with a completion code, which Prolific uses to process your payment.

:::institute
There are no other recipients of study data. Parlando does not use analytics, advertising or other third-party services in the participant pages.
:::
:::railway
Railway Corporation (United States) hosts the Parlando server and stores the research database as a processor. The stored data remain in the chosen Railway region, but Railway states that its primary processing operations take place in the United States. For transfers to the United States, Railway lists certification under the EU-U.S. Data Privacy Framework, and its [data processing agreement](https://railway.com/legal/dpa) incorporates the EU Standard Contractual Clauses. Railway keeps HTTP logs, including IP addresses, for {{Railway log retention}}, and deletes or anonymizes customer data when the customer account is deleted.

There are no other recipients of study data. Parlando does not use analytics, advertising or other third-party services in the participant pages.
:::

### Your rights

Where applicable, you may request access, rectification, erasure, restriction, portability and object to processing. Where processing relies on consent, you may withdraw it without affecting the lawfulness of earlier processing. You may complain to a competent supervisory authority.
To request access, correction, deletion, or withdrawal of consent, email {{study contact email}} stating the study’s responsible contact person ({{your name}}), your study-specific participant ID or Prolific ID, and the action you would like us to take. You do not need to give a reason for withdrawing consent. The informed consent form includes an email template.

Please submit requests concerning research contributions before the planned anonymization at the end of the study ({{end date}}). After anonymization, there is no means to access, modify or delete individual records; only the anonymized dataset as a whole can be accessed.
Recruitment verification is handled through Prolific. For requests concerning study data, the study conductor matches the supplied participant identifier to the study record and, where needed, confirms the request through the participant’s Prolific account.

Under [Article 11 GDPR (DSGVO)](https://eur-lex.europa.eu/eli/reg/2016/679/oj/eng/), we need not retain or collect additional identifying information solely to comply with the GDPR when identification is unnecessary for our processing purposes. If we can demonstrate that we cannot identify you, we will inform you where possible. In that case, Articles 15–20 do not apply unless you provide additional information enabling identification. Pseudonymization alone does not establish this condition: we must consider available identifiers and other means of linking records to you. This is distinct from genuine anonymization.

For questions or concerns about how your personal data are handled, contact {{institute}} at {{email}}. This is the study’s internal contact, not an independent supervisory authority.

You have the right to lodge a complaint with a data-protection supervisory authority, particularly in the EU/EEA country where you normally live, work, or where the alleged infringement occurred. Contact details are available in the [official directory of supervisory authorities](https://www.edpb.europa.eu/contact/file-a-complaint_en). You do not need to contact the study team first.

The supervisory authority responsible for Saarland University is:

> Unabhängiges Datenschutzzentrum Saarland
> (Saarland data protection authority)
> Fritz-Dobisch-Straße 12
> 66111 Saarbrücken
> Germany
> Email: poststelle@datenschutz.saarland.de
> Telephone: +49 681 94781-0

Complaints can be submitted through its [complaint page](https://www.datenschutz.saarland.de/online-dienste/beschwerde-kontrollanregung). The university’s data protection officer named above is a separate internal contact.

### Further information

The study described in the informed consent uses speech as its primary means of communication and collects dialogue and game-interaction data as part of the research task. Taking part therefore involves the described microphone, transcript and gameplay processing. Your Prolific ID supports verification and payment administration as well as locating records for your requests. These are requirements of the described study workflow; the consent template does not identify a legal obligation to provide these data.

You may decline to start or stop participating at any time. If you do not start, you will not receive compensation. You can mute your microphone or close the study tab to leave voice chat; muting stops transmission of your audio but does not itself end the interaction. For compensation questions after stopping, contact {{study contact email}}. The informed consent describes compensation of {{payment}}, payment through Prolific, and review of verification failures or technical problems. The informed consent does not describe separate optional data collection or an alternative participation route without voice and transcription.
The study evaluates AI chatbots in collaborative games, and your partner may be an AI chatbot. If you are matched with an AI chatbot, you will be informed of this explicitly. According to the informed consent, an unsuccessful human-verification check does not automatically mean rejection or loss of payment: the study team reviews the result and your explanation and refers uncertain authenticity cases to Prolific Support. The study does not conduct profiling or make solely automated decisions that produce legal or similarly significant effects on participants. AI agents are used only as interaction partners for scientific research.

### Official sources

https://eur-lex.europa.eu/eli/reg/2016/679

https://www.gesetze-im-internet.de/ttdsg/__25.html
