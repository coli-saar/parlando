/**
 * ParlandoAudioSink passes received PCM frames and the session's jitter-buffer target through
 * this processor's port. The processor buffers 24 kHz samples, renders at the output device's
 * rate, and reports underruns back to the sink for diagnostics.
 */
/** Mutable 24 kHz PCM queue with linear interpolation for device-rate playback. */
export class PcmPlaybackBuffer {
    samples = [];
    cursor = 0;
    /** Appends signed 16-bit PCM samples normalized to the Web Audio range. */
    append(pcm) {
        for (const sample of pcm)
            this.samples.push(sample / 32768);
    }
    /** Returns the number of source-rate samples that remain available for playback. */
    availableSamples() {
        return Math.max(0, this.samples.length - Math.floor(this.cursor));
    }
    /** Renders one output quantum using linear interpolation between source samples. */
    render(output, sourceSamplesPerOutput) {
        if (!Number.isFinite(sourceSamplesPerOutput) || sourceSamplesPerOutput <= 0) {
            throw new Error("sourceSamplesPerOutput must be finite and positive.");
        }
        let renderedSamples = 0;
        for (let index = 0; index < output.length; index += 1) {
            const leftIndex = Math.floor(this.cursor);
            if (leftIndex >= this.samples.length) {
                output.fill(0, index);
                break;
            }
            const rightIndex = Math.min(leftIndex + 1, this.samples.length - 1);
            const fraction = this.cursor - leftIndex;
            output[index] = this.samples[leftIndex] * (1 - fraction) + this.samples[rightIndex] * fraction;
            this.cursor += sourceSamplesPerOutput;
            renderedSamples += 1;
        }
        this.discardConsumed();
        return { underrun: renderedSamples < output.length, renderedSamples };
    }
    /** Drops oldest unplayed samples until no more than the requested amount remains. */
    trimTo(maxSamples) {
        const boundedMaximum = Number.isFinite(maxSamples) ? Math.max(0, Math.floor(maxSamples)) : 0;
        const excess = this.availableSamples() - boundedMaximum;
        if (excess <= 0)
            return;
        this.samples.splice(0, excess);
        this.cursor = Math.max(0, this.cursor - excess);
    }
    /** Removes samples strictly before the current fractional interpolation cursor. */
    discardConsumed() {
        const consumed = Math.floor(this.cursor);
        if (consumed <= 0)
            return;
        this.samples.splice(0, consumed);
        this.cursor -= consumed;
    }
}
if (typeof AudioWorkletProcessor !== "undefined") {
    /// Plays queued 24 kHz PCM16 through the local device sample rate.
    class ParlandoPlaybackProcessor extends AudioWorkletProcessor {
        buffer = new PcmPlaybackBuffer();
        started = false;
        jitterSamples = 2_400;
        resumeSamples = 960;
        underruns = 0;
        /** Installs the PCM queue receiver for frames delivered by the relay. */
        constructor() {
            super();
            this.port.onmessage = (event) => {
                if (!(event.data instanceof ArrayBuffer)) {
                    this.jitterSamples = Math.max(480, Math.round(event.data.jitterSamples));
                    this.resumeSamples = Math.min(this.jitterSamples, 960);
                    return;
                }
                this.buffer.append(new Int16Array(event.data));
            };
        }
        /** Fills one output quantum after the configured jitter buffer has accumulated. */
        process(_inputs, outputs) {
            const output = outputs[0]?.[0];
            if (!output)
                return true;
            const startThreshold = this.underruns === 0 ? this.jitterSamples : this.resumeSamples;
            if (!this.started && this.buffer.availableSamples() >= startThreshold)
                this.started = true;
            if (!this.started) {
                output.fill(0);
                return true;
            }
            const step = 24_000 / sampleRate;
            const result = this.buffer.render(output, step);
            if (result.underrun) {
                this.started = false;
                this.underruns += 1;
                this.port.postMessage({ type: "playbackUnderrun", count: this.underruns, bufferedSamples: this.buffer.availableSamples() });
            }
            if (this.buffer.availableSamples() > this.jitterSamples * 4)
                this.buffer.trimTo(this.jitterSamples);
            return true;
        }
    }
    registerProcessor("parlando-playback", ParlandoPlaybackProcessor);
}
//# sourceMappingURL=playbackWorklet.js.map