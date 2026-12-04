# Choose typed chat or speech

Participants in a Parlando experiment communicate either by typing or by speaking. The choice is a setting of the experiment, **Communication mode**, and it applies to both players. The game is the same in both modes, so the effect of the modality can be studied by running two experiments of the same game that differ only in this setting.

This guide describes what each mode records, what it requires, and how to pilot it.

## Typed chat

In typed mode, which is the default, the participant interface shows a message history, a text field, and a **Send message** button. Each message is recorded with its text, its sender, and its time on the game clock, with the origin `typed`. No external service is involved, and participants are not asked for microphone access.

## Speech

In speech mode, the participant interface shows a microphone level, a status indicator, and a mute control in place of the text field. The participants' microphone audio is streamed through the host to the partner, so the two participants hear each other live. The audio itself is not stored.

What is recorded depends on two optional services:

- With **speech recognition** (Speechmatics), the host sends each participant's audio to the recognizer and records each final utterance as a message with the origin `voice_transcript`, together with the time of each word. Recognition is also what lets an agent hear a participant.
- With **text to speech** (ElevenLabs), an agent's messages are synthesized and played to the participant. Without it, an agent in a speech experiment is silent.

A human–human speech experiment without recognition records the game actions but no dialogue. For most studies, recognition is therefore required. Selecting **Speech** in the configuration form therefore switches speech recognition on, and while it is switched off, the form shows the warning *Speech recognition is off.*

![The Communication section with Speech selected, showing the voice transport and speech-recognition settings.](../../images/screenshots/configuration-speech-recognition.png)

### Settings

| Setting | Default | Meaning |
| --- | --- | --- |
| Playback jitter buffer | 100 ms | Audio buffered before playback. A larger buffer reduces dropouts on poor connections and increases delay. |
| Post-game voice time | 60 s | How long participants can keep talking after the game has been completed |
| Recognition model | Enhanced | Enhanced favors recognition quality; Standard is the lighter operating point |
| Spoken language | en-US | The language of the participants' speech, as a Speechmatics language code |
| Speechmatics realtime URL | `wss://eu.rt.speechmatics.com/v2` | The recognition endpoint, which determines the region in which audio is processed |
| Maximum transcript delay | 2 s | How long the recognizer may wait for context before finalizing words |
| End-of-utterance silence | 1.2 s | The pause that ends an utterance |
| Synthesis model | Flash v2.5 | The ElevenLabs model for agent speech |
| ElevenLabs voice id | (none) | The voice of the agent; required when text to speech is enabled |

The sample rate, frame duration, and output format are fixed by the audio protocol and should not be changed.

The end-of-utterance silence determines how speech is segmented into messages, and thereby into the units of the corpus. A short value splits utterances at hesitations; a long value merges consecutive utterances and delays an agent's response. Keep it constant across the conditions of a study.

Switching back to **Typed** keeps the speech settings in the configuration, so they are available again when **Speech** is selected. In typed mode, both services remain inactive.

### API keys

The API keys for Speechmatics and ElevenLabs are entered under **Game settings** in the game's dashboard. They are stored on the host, used only by the host, and never sent to browsers, written to configuration revisions, or exported. An experiment that enables a service without a key cannot open intake.

![Game settings with the Speechmatics section, where the realtime URL default and the API key are entered.](../../images/screenshots/game-settings.png)

### Data protection

Speech recognition sends participants' voices to an external processor. The participant information must say so, and participants must consent to it. The consent template **Live voice and transcription** in the configuration's consent section covers live transmission to the partner and to Speechmatics. Choose the Speechmatics region that matches your data-protection requirements; the default endpoint is in the EU. See [Consent and data-protection documentation](consent-and-data-protection.md).

## Piloting speech

Speech has more ways to fail than typed chat, and several depend on the participants' environment. Before opening intake, pilot with two browsers on two different computers or browser profiles, using the public participant address over HTTPS, since browsers allow microphone access only on secure pages and on `localhost`. Check that:

- the browser asks for microphone permission and the level indicator responds;
- each participant hears the other, and mute works;
- a participant who reloads the page reconnects and hears the partner again;
- with recognition enabled, the session log shows the transcripts (**Messages only** in the session view), and the export contains them with word timings;
- with an agent and text to speech, the agent's replies are audible and appear in the log.

The **Operations** page of the game dashboard shows the audio frame rate, dropped frames, and the load on the recognition service while sessions run.

## The corpus in the two modes

In both modes, messages are exported as events of kind `message` with the text, the sender, and the game time. Spoken messages additionally carry `utterance_timing` and a list of `tokens` with start and end times for each word; see [Corpus export format](../../reference/export-format.md). The game time of a transcript is the time at which the recognizer finalized it, which is later than the time at which the speaker started; use the utterance timing for analyses of timing.
