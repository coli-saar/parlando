# Let agents converse in typed chat and speech

Parlando keeps the dialogue channel separate from the game: messages do not pass through the rules and do not change the game state. An agent takes part in the dialogue through two operations only. It receives the partner's messages in `observe_message`, and it sends messages by including `message` in a decision. This interface is the same in typed and spoken experiments, so one agent can be used in both. This guide describes what differs between the two modes from the agent's point of view and what the experimenter must configure.

## Typed chat

In a typed experiment, every message that the participant sends reaches the agent unchanged, as `observe_message(sender, text)`. The agent's messages appear in the participant's chat as soon as Parlando has accepted the decision. Both are recorded as message events with the origins `typed` and `agent`.

The order of events is preserved. If the participant moves and then types, the agent receives the transition first and the message second, in one delivery or in two. If the agent returns a decision with both an action and a message, the message is sent only when the action has been accepted, so that the message can refer to the move without risk of contradicting it.

An agent may send several messages in a row. In a human–agent session, Parlando calls `decide` again after each delivery. An agent that wants to send a second message without waiting for the participant can request a short wakeup, as described in [Control when an agent acts](control-when-an-agent-acts.md).

## Speech

In a speech experiment, the participant speaks into the microphone instead of typing, and the agent's messages are spoken by a speech synthesizer. Parlando performs both conversions on the server, so the agent still receives and produces text:

![Data flows in a human–agent speech session. The participant's audio goes through the Parlando server to the transcription service (Speechmatics); the transcripts reach the agent as messages. The agent's messages go to the speech synthesizer (ElevenLabs), and the resulting audio is played in the participant's browser.](../../images/diagrams/human-agent-session.png)

**From the participant to the agent.** The participant's microphone audio is streamed to the transcription service (Speechmatics). When the service reports the end of an utterance, Parlando records the final transcript as a message with the origin `voice_transcript` and delivers it to the agent through `observe_message`. Partial transcripts are not delivered. The end of an utterance is detected by a pause; its length is the experiment setting **End-of-utterance silence (seconds)** (`speechmatics.end_of_utterance_silence_trigger`, 1.2 seconds by default). A participant who pauses in mid-sentence may therefore produce two messages.

**From the agent to the participant.** Each message in an agent's decision is recorded first and then sent to the speech synthesizer (ElevenLabs). The synthesized audio is played in the participant's browser. The export records when the audio was published and the timing of each spoken word, attached to the original message.

Neither the participant's audio nor the synthesized audio is stored. The corpus contains the transcripts, the agent's message texts, and their timings.

### Turn-taking and latency in speech

Speech introduces delays that typed chat does not have. A turn passes through end-of-utterance detection, transcription, the agent's decision, and synthesis before the participant hears a response. The agent can influence only its own part. Agents that use language models should keep their responses short, both to reduce generation time and because long synthesized turns are hard for participants to interrupt or remember.

Transcripts are recognizer output, not what the participant said. They can contain recognition errors, and numbers and amounts are formatted (for example, "£17.25" for "seventeen pounds and twenty-five pence"). An agent that parses instructions should accept the formatted forms. The timed tokens in the export keep the spoken forms.

### Configuration

The communication mode is an experiment setting, not a property of the game or the agent. To use an agent in a speech experiment:

1. Under **Game settings** in the game's dashboard, enter the Speechmatics and ElevenLabs API keys. They are stored on the host, never shown to participants, and never exported.
2. In the experiment's **Configuration**, set **Communication mode** to **Speech**.
3. Under **Speech recognition**, select **Enable speech recognition** and set the **Spoken language**. Without recognition, the agent receives no messages from the participant.
4. Under **Text to speech**, select **Enable text to speech** and enter an **ElevenLabs voice id**. Without synthesis, the agent's messages are recorded but the participant does not hear them.

[Choose typed chat or speech](../run/choose-typed-chat-or-speech.md) describes all settings of the speech mode and how to pilot it.

## Writing an agent for both modes

Because messages arrive as text in both modes, an agent written for typed chat runs unchanged in a speech experiment. Its behavior may nevertheless need adjustment:

- Transcripts lack the punctuation and capitalization that participants type, and recognition errors occur. Interpretation should be tolerant, for example by matching words rather than exact phrases.
- Spoken utterances are often split at pauses or contain self-corrections. An agent that responds to every message may respond to an incomplete instruction. Waiting briefly before responding, with a wakeup, reduces this.
- The agent's own messages are spoken aloud. Symbols, abbreviations, and formatting that read well on screen may be pronounced poorly.

If an agent should behave differently in the two modes, give it a setting, such as `mode: speech` in its remote configuration, rather than inferring the mode from the messages. The setting is then recorded with each session.
