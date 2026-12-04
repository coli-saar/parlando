/**
 * Freight sound: synthesized with Web Audio, no sample files.
 *
 * Owns one AudioContext and a small graph of one-shot sounds: rail clacks driven by
 * distance travelled, couplings, loading thuds and a two-tone horn, fired by the
 * replay on events.
 * There is deliberately no continuous sound (no engine or factory tone, no wheel
 * roar): a held background sound was found annoying. The context starts suspended
 * until a user gesture (`resume`), exactly like the hotel's lift sound; every
 * method is a no-op when audio is unavailable, muted or the tab is hidden.
 */
export interface FreightSound {
  /** Unlocks audio after a user gesture. */
  resume(): void;
  /** A single rail joint clack; `gain` 0..1. */
  clack(gain: number): void;
  /** Coupling or uncoupling clank. */
  clank(): void;
  /** Loading thud. */
  thud(): void;
  /** Horn blast. */
  horn(): void;
  /** Silences everything and stops continuous sources. */
  setMuted(muted: boolean): void;
  dispose(): void;
}

/** Builds the sound system; returns an inert object if Web Audio cannot start. */
export function createFreightSound(): FreightSound {
  let ctx: AudioContext | undefined;
  try { ctx = new AudioContext(); } catch { ctx = undefined; }
  const inert: FreightSound = { resume() {}, clack() {}, clank() {}, thud() {}, horn() {}, setMuted() {}, dispose() {} };
  if (!ctx) return inert;
  const ac = ctx;
  let muted = false;
  const master = ac.createGain();
  master.gain.value = 0.7;
  master.connect(ac.destination);

  /** One second of white noise reused by every noise source. */
  const noiseBuffer = ac.createBuffer(1, ac.sampleRate, ac.sampleRate);
  const data = noiseBuffer.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  const noise = () => { const s = ac.createBufferSource(); s.buffer = noiseBuffer; s.loop = true; return s; };


  /** Plays a decaying burst: noise through a filter plus an optional sine. */
  const burst = (freq: number, q: number, dur: number, gain: number, sine?: number) => {
    if (muted || ac.state !== "running" || document.hidden) return;
    const t = ac.currentTime;
    const g = ac.createGain(); g.gain.setValueAtTime(gain, t); g.gain.exponentialRampToValueAtTime(0.0008, t + dur);
    const f = ac.createBiquadFilter(); f.type = "bandpass"; f.frequency.value = freq; f.Q.value = q;
    const n = noise(); n.connect(f).connect(g).connect(master); n.start(t); n.stop(t + dur + 0.05);
    if (sine) {
      const o = ac.createOscillator(); o.frequency.value = sine; o.type = "sine"; o.connect(g); o.start(t); o.stop(t + dur);
    }
  };
  return {
    resume() { if (ac.state === "suspended") void ac.resume().catch(() => {}); },
    clack(gain) { burst(1800, 1.5, 0.07, 0.25 * gain, 160); },
    clank() { burst(900, 3, 0.35, 0.5, 130); burst(2600, 4, 0.12, 0.25); },
    thud() { burst(200, 1, 0.25, 0.5, 70); },
    horn() {
      if (muted || ac.state !== "running" || document.hidden) return;
      const t = ac.currentTime;
      const g = ac.createGain();
      g.gain.setValueAtTime(0, t); g.gain.linearRampToValueAtTime(0.22, t + 0.08);
      g.gain.setValueAtTime(0.22, t + 1.0); g.gain.exponentialRampToValueAtTime(0.001, t + 1.5);
      const f = ac.createBiquadFilter(); f.type = "lowpass"; f.frequency.value = 1400;
      for (const hz of [311, 392, 466]) { const o = ac.createOscillator(); o.type = "sawtooth"; o.frequency.value = hz; o.connect(f); o.start(t); o.stop(t + 1.6); }
      f.connect(g).connect(master);
    },
    setMuted(m) { muted = m; master.gain.setTargetAtTime(m ? 0 : 0.7, ac.currentTime, 0.05); },
    dispose() {
      void ac.close().catch(() => {});
    }
  };
}
