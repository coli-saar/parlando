---
id: "BR"
title: "Brazil"
description: "LGPD starting point, including Articles 9, 18, 20 and 41. Confirm the applicable research/public-sector rules."
order: 6
---

Selected template: Brazil
Last reviewed: {{DATE_LAST_REVIEWED}}

### Study operator and public contact details

- Institution: {{your institution}}
- Study contact: {{your name}}, Researcher
- Email: {{your email}}

### Study data handling

We collect dialogue and game data from a collaborative two-player game to study communication and human–AI interaction and evaluate AI chatbots. Your partner may be another participant or an AI chatbot. The study is intended for participants aged 18 or older.

The study collects your Prolific ID or other recruitment identifier, live microphone audio, a random study-specific participant ID, game actions and timing, achieved scores, and transcripts of messages. These data come from your participation, microphone input, recruitment information, and records generated during the game. Research records remain linked to your recruitment identifier during the study and are not anonymous during that period.

Parlando does not write participant IP addresses to its research database or corpus exports. Hosting services, web servers, firewalls, or reverse proxies may separately record IP addresses and access logs. {{TODO: State whether this deployment records hosting logs, the data recorded, purposes, access, and retention.}}

### Controller and privacy contact

Study enquiries can be directed to {{your name}} at {{your institution}}, {{your email}}.
{{LEGAL_CONTROLLER_NAME_ADDRESS_EMAIL_AND_DPO_OR_REPRESENTATIVE_IF_APPLICABLE}}

### Collection and use

- Your recruitment identifier is used for recruitment verification, participation and payment administration, and locating records for access, correction, deletion, or withdrawal requests.
- Live microphone audio enables communication with your partner and is sent to Speechmatics for real-time transcription. Parlando does not store raw microphone audio. {{TODO: Verify Speechmatics' audio retention and deletion arrangements under the service configuration and agreement used for this study; do not assume immediate deletion.}}
- Game actions, timing, scores, study identifiers, and transcripts are collected for the research described above. After verified anonymization, the research data will be reused for scientific research and published.
- When your partner is an AI agent, it receives transcribed text rather than your microphone audio. The text-to-speech service receives text written by the agent. {{TODO: Name the AI and text-to-speech providers and confirm the information each receives, processing locations, retention, and any further use.}}

After a two-person game completes normally, live voice may remain open for up to one minute. Speech during this final minute is not transcribed or stored by Parlando. Participants can mute their microphone or end voice chat immediately.

Participation is voluntary. {{TODO: Specify which data are required to participate, any optional collection, and available alternatives if a participant declines.}}

### Storage, retention and disclosure

During the study, research records are stored in pseudonymized form on {{server}} under {{institute}} research-data guidelines. The separate recruitment link allows the study conductor to locate your contributions. {{TODO: Specify storage countries, authorized readers, hosting providers, backup arrangements, and retention of any separately required administrative records.}}

The recruitment identifier is kept separately from normal research and corpus exports and is scheduled for deletion when the study ends ({{end date}}). After that date, the study conductor anonymizes the research data by removing recruitment links and reviewing and removing identifying content. Once anonymization is complete, individual contributions can no longer be located by identity. {{TODO: Confirm how deletion and anonymization apply to backups, exports, recipients' copies, and outstanding requests.}}

Only after anonymization has been completed and verified will the research dataset be made publicly available at {{zenodo, huggingface}} under {{license}} for further scientific use.

Recipients during participation include your interaction partner and Speechmatics for audio transcription, with AI and text-to-speech services involved when an AI partner is used. {{TODO: Confirm the complete recipient list and each provider's processing locations, retention, and contractual arrangements.}}

### Cookies and similar technologies

Parlando's participant client does not set cookies. It uses browser session storage (`parlando.participant.<server URL>`) to hold an authentication credential so that you can reload the page or reconnect in the same tab without losing access to your study session. This storage is scoped to the tab and normally ends when the tab is closed; browser session-restoration features may retain it. Clearing it can prevent you from reconnecting to the same participation session. If browser storage is unavailable, the credential remains in memory for the current page only.

For signed-in study administrators, Parlando uses first-party authentication cookies. The hosting dashboard cookie (`parlando_host` or `__Host-parlando_host`, possibly with a port-specific suffix) expires after 12 hours. The experiment administration cookie (`parlando_admin`), where that sign-in interface is used, expires after 30 days; its server-side session also expires after seven days of inactivity. Signing out clears the corresponding cookie and revokes that session. These cookies support administrator access, not participant tracking.

If the study uses the Counterweight Hotel game, it also stores display preferences (reduced motion, lift animation and viewing angle) in local storage under `counterweight-hotel.view`. These preferences have no application-set expiry and remain until browser site data is cleared. Clearing them resets the display preferences.

You can clear or block cookies and browser storage using your browser's site-data settings. Blocking or clearing authentication storage may interrupt sign-in or reconnection. Parlando itself does not include advertising or analytics cookies. Additional games, embedded services or hosting components may have their own storage behavior; the study operator must describe any such additions in this notice before deployment.

### Brazilian disclosures

{{LEGAL_BASIS_PER_PURPOSE_LEGITIMATE_INTERESTS_AND_SPECIAL_CATEGORY_CONDITIONS_IF_APPLICABLE}}
{{CONTROLLER_ENCARREGADO_CONTACT_PROCESSING_AGENTS_RESPONSIBILITIES_SHARED_USE_AND_REFUSAL_OF_CONSENT}}
{{INTERNATIONAL_TRANSFER_DESTINATIONS_RECIPIENTS_SAFEGUARDS_AND_HOW_TO_OBTAIN_A_COPY_OR_NONE}}

### Your rights

Subject to LGPD conditions, you may request confirmation of processing, access, correction, anonymization/blocking/deletion of unnecessary or unlawfully processed data, portability, and information about sharing. You may revoke consent and request deletion of consent-based data, subject to statutory exceptions. You may petition the ANPD.
To request access, correction, deletion, or withdrawal of consent, email {{study contact email}} with the study name, your study-specific participant ID or recruitment identifier, and {{the action to take}}. You do not need to give a reason for withdrawing consent. The informed consent form includes an email template.

Please submit requests concerning research contributions before the planned anonymization at the end of the study ({{end date}}). After completed anonymization, we cannot locate contributions by identity. You can still contact us about any identifiable records that remain.
{{TODO: Specify proportionate identity verification, applicable request procedures and limits, and the competent regulator's complaint contact or link.}}
{{WHICH_DATA_ARE_REQUIRED_BY_LAW_CONTRACT_OR_PARTICIPATION_AND_CONSEQUENCES_OF_NOT_PROVIDING_THEM}}
{{WHETHER_SIGNIFICANT_AUTOMATED_DECISIONS_OR_PROFILING_OCCUR_LOGIC_EFFECTS_AND_REVIEW_RIGHTS}}

### Official sources

https://www.planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709.htm
https://www.gov.br/anpd/pt-br/assuntos/titular-de-dados
