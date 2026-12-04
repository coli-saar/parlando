# Audio transport

Parlando provides a reusable audio transport for two-player dialogue games. It carries live microphone audio between browsers, supplies the same incoming stream
to server-side speech recognition, and returns synthesized agent speech to
browsers. Game authors can add voice without implementing media framing,
buffering, provider credentials, or playback queues in each game.

## Data flow

Each human browser opens one authenticated bidirectional WebSocket:

```text
Browser A microphone ─┬─> Parlando room relay ─> Browser B playback
                      └─> TranscriptionProvider ─> conversation and agents

agent::Response::Message ─> TTS provider ─> Parlando room relay ─> browser playback
```

Partner relay, transcription, and agent playback are independent consumers. A slow or failed transcription provider does not block partner audio. Synthesized agent audio enters the outbound room relay directly and is not transcribed again.

## Session and authentication

The participant page is mounted at `/e/{game_id}~{experiment_id}/` on a shared
host and `/e/{experiment_id}/` on a custom single-game host. After joining a
room, the browser sends `POST api/sessions/{public_session_id}/audio-session`
relative to the participant page, using its participant bearer credential.
When voice is enabled, the response contains the following fields.

- the `ws/audio/{public_session_id}` path under the same participant scope;
- an opaque, random token valid for one minute and one WebSocket upgrade;
- protocol version, sample rate, channel count, frame duration, and jitter-buffer target.

Token claims remain in server memory. The token is bound to the current room, participant session, and authoritative role, and it is removed when used. Production deployments must use HTTPS/WSS so microphone audio and the query token are encrypted in transit. Avoid query-string logging at reverse proxies even though the token contains no readable participant data.

## Version 1 wire format

Version 1 uses raw signed 16-bit little-endian PCM at 24 kHz, mono, in 20 ms frames. A binary WebSocket message is exactly 973 bytes:

| Offset | Size | Encoding | Meaning |
| --- | ---: | --- | --- |
| 0 | 1 byte | unsigned | protocol version `1` |
| 1 | 4 bytes | big-endian `u32` | connection-local sequence number |
| 5 | 8 bytes | big-endian `u64` | capture timestamp in milliseconds |
| 13 | 960 bytes | PCM16LE | 480 mono samples, or 20 ms |

One direction uses about 49 kB/s before WebSocket/TLS overhead. Raw PCM is deliberately simple and observable, but less bandwidth-efficient than a compressed codec and subject to TCP head-of-line blocking.

The same binary shape is used in both directions. Browsers may therefore receive partner microphone frames and server-generated agent frames through the same playback queue. JSON text messages on the socket carry control state such as transcription readiness or errors.

## Browser capture and playback

`ParlandoAudioSink` owns browser media setup:

- a capture AudioWorklet converts the selected microphone to 24 kHz PCM16 frames;
- the WebSocket sends complete frames only while the microphone is enabled;
- participant muting gates outbound frames and disables the transport-owned cloned track while leaving playback and the local level probe active;
- a playback AudioWorklet converts 24 kHz PCM to the output-device rate with linear interpolation;
- worklet entry modules are self-contained so consumer bundlers can emit them as standalone assets or data/blob modules;
- playback starts after the configured jitter target, normally 100 ms;
- after an underrun, playback resumes after a smaller 40 ms recovery buffer;
- very stale buffered audio is discarded so latency cannot grow without bound;
- every playback underrun is recorded as an `audio_playback_underrun` voice diagnostic.

Microphone preparation happens before room entry. Waiting-room startup reuses that prepared input for one audio-transport connection attempt; a WebSocket or worklet failure cleans up only the partial transport and never reacquires the microphone in a retry loop.

Mute is a participant-controlled transport preference rather than a voice disconnect. The browser preserves it across automatic audio reconnection, continues to play partner or agent audio, and shows the still-local microphone level in a colorless meter with an explicit muted label. Quiet audio does not determine transport liveness; the game channel owns heartbeat-based liveness independently. A deliberate leave resets the next session to the default live-microphone state.

Normal completion of a voice-enabled human–human session keeps the two existing browser audio
connections open for a farewell period (`voice.post_completion_seconds`, default 60 seconds). The session result is already final, and
the server rejects further game input. It relays PCM between the participants without sending those
frames to transcription, then closes both audio connections at the server-owned deadline. Other
terminal causes, human–agent sessions, and completions without both audio roles connected receive no
farewell period.

Agent TTS is finite audio rather than a naturally clocked microphone. The server sends the initial jitter-buffer window immediately, then schedules later frames against absolute 20 ms deadlines. Absolute deadlines prevent per-frame processing and timer overhead from accumulating until the browser buffer runs dry.

## Transcription boundary

The server creates one `TranscriptionProvider` session per human microphone stream. Providers receive canonical `AudioFrame` values and emit provider-neutral events:

- `Ready`;
- `FinalUtterance` with formatted text, utterance timing, independently timed tokens, and stable result ids;
- `Failed`.

Only final utterances are durable. Parlando deduplicates provider results, persists a `voice_transcript` conversation message, broadcasts it on the game WebSocket, and calls `agent::Agent::observe_message` with the speaker and text. Typed messages reach an agent through the same callback. Speechmatics is the current hosted implementation and is contacted only by the server. Its API key is never returned to a browser. A future local recognizer can implement the same provider trait without changing browser or agent code.

The provider connection may become ready while participants are still waiting, because provider
readiness is one of the conditions for starting a voice-enabled game. Parlando does not send PCM to
that connection until the room enters `running`. Waiting-room speech is therefore neither
transcribed nor persisted. The first accepted in-game PCM frame establishes the bridge from the
provider's media timeline to the session's `game_time_ms` clock. The server records
which 20 ms frames enter the provider queue, then maps supplied-sample offsets
through those frames' capture timestamps. Mute intervals and dropped frames do
not advance the provider clock, but their capture-time gaps remain in stored
boundaries. Each replacement connection establishes its own correspondence.
Adjacent frame intervals are kept non-overlapping when browser dispatch jitter
produces equal or closely spaced timestamps.

Speechmatics entity output is explicitly enabled. The final formatted utterance
can contain `£17.25`, while its timed tokens retain the spoken words “seventeen
pounds and twenty five pence.” Punctuation is retained as a separate category and
can have zero duration. Results already use absolute offsets within the supplied
audio stream; metadata offsets are not added to them.

Stored boundaries are estimates. The first frame's server receipt time anchors
the capture clock, so initial transport latency and browser scheduling can affect
absolute session alignment. ASR word boundaries are also approximate. A missing
frame cannot be transcribed, and interrupted provider sessions may lose pending
finals; preserving clock gaps does not recover missing speech.

The version 1 relay does not persist raw audio. When Speechmatics is configured,
it receives the live microphone stream for recognition. A study that requires
all audio processing to remain on institutional infrastructure cannot yet use the
included transcription provider; the provider-neutral interface leaves room for
a local implementation.

## Text-to-speech boundary

Agents speak by returning `agent::Response::Message`. Parlando persists that text first, asks the configured streaming TTS provider for 24 kHz mono PCM, and publishes the resulting frames through the room relay. Game implementations and browser clients must not call a TTS service or publish audio directly.


The ElevenLabs provider requests synchronized character alignment and groups
normalized spoken characters into words across chunk boundaries. Alignment
positions are cumulative within one synthesis request. Parlando maps these
positions onto the game clock at the start of audio publication and records the
speech interval and tokens against the original message after publication
succeeds. The dashboard and corpus export attach these timings to that message;
they do not create a second conversation message.

Publication time estimates playback onset. It does not measure when a listener
hears each word, because network transit and browser buffering introduce delay.
Agent tokens carry no ASR confidence, and generated PCM is not persisted.
Providers without alignment still publish audio and retain the speech interval,
but provide no token boundaries.

## Deployment and scaling

Active audio rooms, one-use tokens, and playback queues are process-local. Run one server process or configure sticky routing so all HTTP and WebSocket requests for a room reach the same instance. A future multi-instance deployment needs a shared room/media backplane rather than ordinary stateless load balancing.

Bounded queues protect the game server from slow clients. When an outbound queue is full, live frames may be dropped; the browser buffer is designed to recover and report an underrun instead of allowing unbounded latency. Monitor voice diagnostics and WebSocket close/error rates during real studies.

## Configuration

Configure non-secret audio settings in the inactive experiment's dashboard form; [Experiment configuration](experiment-configuration.md#voice-transport-voice) lists them.
Set `communication.mode` to `speech`, then enable `transcription` and `tts` when the study requires
them. In `typed` mode the server accepts participant messages over the game connection and keeps the audio transport and both speech providers inactive. Protocol version 1 fixes `voice.sample_rate_hz` at 24000,
`voice.frame_duration_ms` at 20, mono PCM, and a TTS output format compatible with
24 kHz PCM. The normal initial jitter target is 100 ms.

Add Speechmatics and ElevenLabs credentials under **Game settings** in the
game dashboard.
Parlando has no environment-variable fallback for provider secrets. Configure
the exact Speechmatics realtime URL, ElevenLabs base URL, recognition behavior,
and ElevenLabs voice in the experiment revision. Provider keys remain outside
experiment revisions and exports.
