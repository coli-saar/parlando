/**
 * Animation of the chamber: tweens between successive views and plays observed cues.
 *
 * `useScenePlayer` owns the time-varying state of one scene. It receives each new view with
 * the pose that `buildModel` derived from it and returns, for every animation frame, the pose to
 * draw (the previous pose eased towards the new one, plus transient offsets) and a set of effects
 * (`Fx`) for things that are not positions: a trembling rope, a whipping rope, sound waves, a
 * slipping knot, a snapping rung. Lasting changes are therefore animated purely by diffing; only
 * the observation of a transition adds motion that leaves nothing behind. Each transition `id`
 * plays its observation exactly once, and a transition already present when the scene first
 * appears is never replayed.
 *
 * Consumers may rely on: `frame.pose` containing every key of the newest model's pose; `frame.fx`
 * being fully populated; the scene snapping (no tween) on the first frame, on a chamber change and
 * on a `restarted` cue; and all durations shrinking under `prefers-reduced-motion` while
 * the same information (what moved, where, which cue) is still shown.
 */
import { useEffect, useReducer, useRef } from "react";
import type { GameTransition } from "@coli-saar/parlando-client/react";
import type { CueKind, EndId, Observation, PlaceKey, View } from "./game";
import type { Layout, Pt } from "./layouts";
import { key, type Pose, type SceneModel, type Who } from "./sceneModel";

/** Effects drawn on top of the pose; all fields are neutral when no cue is playing. */
export interface Fx {
  /** Amplitude (scene units) and phase of the wobble travelling along taut ropes. */
  tremble: number;
  phase: number;
  /** A rope whipping off the beam towards the floor, with progress 0..1. */
  whip: { t: number; from: Pt; via: Pt; to: Pt } | null;
  /** Opacity of the coil while it lands after a run-off. */
  coilOpacity: number;
  /** Progress 0..1 of the bell's sound waves. */
  sound: number | null;
  /** Progress 0..1 of the wheel's creak marks. */
  creak: number | null;
  /** Extra bell swing in degrees. */
  bellSway: number;
  /** A knot at a railing post sliding off or cinching tight. */
  knot: { post: number | null; mode: "slip" | "catch"; t: number; who: Who | null; end: EndId | null } | null;
  /** Progress 0..1 of a ladder rung snapping. */
  rung: number | null;
  /** Lean in degrees of each figure about its feet. */
  lean: Partial<Record<Who, number>>;
  /** Opacity of the restart flash. */
  flash: number;
}

/** What the scene draws for one animation frame. */
export interface Frame { pose: Pose; fx: Fx; busy: boolean }

/** A cue being played and the moment it started. */
interface Active { cue: Observation; t0: number }

/** What a cue animator may consult and edit. */
interface Ctx {
  pose: Pose;
  fx: Fx;
  model: SceneModel;
  layout: Layout;
  view: View;
  /** Scale for displacements: smaller when the user prefers reduced motion. */
  amp: number;
}

const { sin, PI } = Math;
const clamp = (v: number, lo = 0, hi = 1) => Math.min(hi, Math.max(lo, v));
/** Smooth start and finish. */
const ease = (t: number) => (t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2);
/** 0 at both ends of 0..1, 1 in the middle. */
const bump = (t: number) => sin(PI * clamp(t));
/** Progress of `t` through the window [a, b], clamped to 0..1. */
const within = (t: number, a: number, b: number) => clamp((t - a) / (b - a));

/** Shift an entity's position, when it exists in the pose. */
function nudge(pose: Pose, id: string, dx: number, dy: number): void {
  if (key.x(id) in pose) pose[key.x(id)] += dx;
  if (key.y(id) in pose) pose[key.y(id)] += dy;
}

/** Moves only the figure of `who`. */
function shiftFigure(c: Ctx, who: Who, dx: number, dy: number): void {
  nudge(c.pose, who, dx, dy);
}

/** Moves the figure of `who` together with the ends it holds standing and the loads tied to them. */
function shiftActor(c: Ctx, who: Who, dx: number, dy: number): void {
  shiftFigure(c, who, dx, dy);
  for (const e of c.model.ends) {
    if (e.heldBy.includes(who) && e.hungBy.length === 0) shiftEnd(c, e.end, dx, dy, false);
  }
}

/** Moves a rope end, optionally with whoever hangs on it, and with any load tied to it. */
function shiftEnd(c: Ctx, end: EndId, dx: number, dy: number, withHangers = true): void {
  nudge(c.pose, key.end(end), dx, dy);
  for (const l of c.model.loads) if (l.tiedTo === end) nudge(c.pose, key.load(l.load), dx, dy);
  if (withHangers) for (const f of c.model.figures) if (f.hungOn === end) nudge(c.pose, f.who, dx, dy);
}

/** Centre of a place's floor. */
function centre(layout: Layout, p: PlaceKey | null): Pt | null {
  const s = p && layout.places[p];
  return s ? { x: (s.x0 + s.x1) / 2, y: s.y } : null;
}

/** Sign of horizontal travel from the walker towards the cue's destination. */
function direction(c: Ctx, cue: Observation): number {
  const here = c.pose[key.x(cue.who ?? "you")] ?? 400;
  return Math.sign((centre(c.layout, cue.to)?.x ?? here) - here) || 1;
}

/** One cue's duration (ms) and its effect on the frame at progress `t`. */
const CUES: Record<CueKind, { ms: number; run(cue: Observation, t: number, c: Ctx): void }> = {
  taut: {
    ms: 1000,
    run: (_, t, c) => { c.fx.tremble = Math.max(c.fx.tremble, 3.2 * c.amp * (1 - t) ** 2); c.fx.phase = t * 36; }
  },
  inched: {
    ms: 1100,
    run: (cue, t, c) => {
      if (cue.end !== null) shiftEnd(c, cue.end, 0, -15 * c.amp * bump(t));
      c.fx.tremble = Math.max(c.fx.tremble, 1.6 * c.amp * (1 - t)); c.fx.phase = t * 30;
    }
  },
  heldFast: {
    ms: 800,
    run: (cue, t, c) => {
      c.fx.tremble = Math.max(c.fx.tremble, 4.5 * c.amp * (1 - t) ** 2); c.fx.phase = t * 60;
      if (cue.who) shiftFigure(c, cue.who, 0, 3 * c.amp * bump(within(t, 0, 0.3)));
    }
  },
  ranOff: {
    ms: 1400,
    run: (_, t, c) => {
      const top = centre(c.layout, c.layout.beam.top) ?? c.layout.beam.anchor;
      const floor = centre(c.layout, c.layout.beam.bottom) ?? c.layout.beam.anchor;
      const a = c.layout.beam.anchor;
      c.fx.whip = { t, from: { x: top.x, y: a.y - 6 }, via: { x: a.x, y: a.y - 80 }, to: { x: floor.x, y: floor.y - 8 } };
      c.fx.coilOpacity = within(t, 0.5, 0.75);
      if ("coil.y" in c.pose) c.pose["coil.y"] -= 60 * c.amp * (1 - ease(within(t, 0.45, 0.85))) * c.fx.coilOpacity;
    }
  },
  creaked: {
    ms: 1300,
    run: (cue, t, c) => {
      if ("wheel" in c.pose) c.pose.wheel += cue.amount * 0.9 * c.amp * bump(t) ** 1.5;
      c.fx.creak = t;
      c.fx.bellSway += 3 * c.amp * sin(t * PI * 5) * (1 - t);
    }
  },
  rang: {
    ms: 2800,
    run: (_, t, c) => {
      c.fx.sound = t;
      c.fx.bellSway += 24 * c.amp * sin(t * PI * 9) * (1 - 0.7 * t);
    }
  },
  ropeShort: {
    ms: 1500,
    run: (cue, t, c) => {
      if (!cue.who) return;
      const here = c.pose[key.x(cue.who)] ?? 0;
      const goal = clamp((centre(c.layout, cue.to)?.x ?? here) - here, -120, 120) * 0.4;
      const out = t < 0.5 ? ease(t / 0.5) : 1 - ease(within(t, 0.55, 1));
      shiftActor(c, cue.who, goal * out * c.amp, 0);
      c.fx.lean[cue.who] = 10 * Math.sign(goal) * out * c.amp;
      if (t > 0.45 && t < 0.9) { c.fx.tremble = Math.max(c.fx.tremble, 5 * c.amp * (1 - within(t, 0.45, 0.9))); c.fx.phase = t * 50; }
    }
  },
  tooHeavy: {
    ms: 1200,
    run: (cue, t, c) => {
      if (!cue.who) return;
      const dir = direction(c, cue);
      shiftFigure(c, cue.who, dir * c.amp * (5 * bump(t) + 2.5 * sin(t * PI * 8) * (1 - t)), 0);
      c.fx.lean[cue.who] = 16 * dir * bump(within(t, 0, 0.8)) * c.amp;
    }
  },
  tugged: {
    ms: 1000,
    run: (cue, t, c) => {
      const swing = 9 * c.amp * sin(t * PI * 7) * (1 - t);
      const dir = direction(c, cue);
      if (cue.who) shiftFigure(c, cue.who, dir * swing, 0);
      const other: Who = cue.who === "partner" ? "you" : "partner";
      shiftFigure(c, other, -dir * swing, 0);
      c.fx.tremble = Math.max(c.fx.tremble, 2.5 * c.amp * (1 - t)); c.fx.phase = t * 45;
    }
  },
  knotSlipped: { ms: 1500, run: (cue, t, c) => { c.fx.knot = { post: cue.post, mode: "slip", t, who: cue.who, end: cue.end }; } },
  knotCaught: { ms: 1300, run: (cue, t, c) => { c.fx.knot = { post: cue.post, mode: "catch", t, who: cue.who, end: cue.end }; } },
  ladderSnapped: {
    ms: 1600,
    run: (cue, t, c) => {
      if (!cue.who || !c.layout.ladder) return;
      const x0 = c.pose[key.x(cue.who)] ?? 0;
      const toLadder = c.layout.ladder.x + 8 - x0;
      const lateral = ease(within(t, 0, 0.2)) * (1 - ease(within(t, 0.78, 1)));
      const climb = ease(within(t, 0.2, 0.45)) * (1 - within(t, 0.45, 0.65) ** 2);
      shiftActor(c, cue.who, toLadder * lateral, -66 * climb * c.amp);
      if (t > 0.45) c.fx.rung = within(t, 0.45, 1);
    }
  },
  balked: {
    ms: 1600,
    run: (cue, t, c) => {
      const gap = c.layout.gap;
      if (!cue.who || !gap) return;
      const x0 = c.pose[key.x(cue.who)] ?? 0;
      const spec = cue.place ? c.layout.places[cue.place] : undefined;
      const towards = gap.x + gap.w / 2 > x0 ? 1 : -1;
      const edge = spec ? (towards > 0 ? spec.x1 - 10 : spec.x0 + 10) : x0;
      const reach = (edge - x0) * (ease(within(t, 0, 0.35)) * (1 - ease(within(t, 0.72, 1))));
      shiftActor(c, cue.who, reach, 0);
      const wobble = within(t, 0.35, 0.72);
      c.fx.lean[cue.who] = towards * (16 * sin(wobble * PI * 5) * (1 - wobble) + 8 * bump(wobble)) * c.amp;
    }
  },
  climbedOn: {
    ms: 1100,
    run: (_, t, c) => {
      for (const f of c.model.figures) shiftActor(c, f.who, 0, 40 * c.amp * (1 - ease(t)));
    }
  },
  restarted: { ms: 650, run: (_, t, c) => { c.fx.flash = 0.9 * (1 - t); } }
};

/** The wave of a rope end hurled from `from` over `via` onto `to`: a quadratic Bezier point. */
export function whipPoint(w: NonNullable<Fx["whip"]>, s: number): Pt {
  const u = 1 - s;
  return {
    x: u * u * w.from.x + 2 * u * s * w.via.x + s * s * w.to.x,
    y: u * u * w.from.y + 2 * u * s * w.via.y + s * s * w.to.y
  };
}

/** A neutral effects record. */
function quiet(): Fx {
  return { tremble: 0, phase: 0, whip: null, coilOpacity: 1, sound: null, creak: null, bellSway: 0, knot: null, rung: null, lean: {}, flash: 0 };
}

/** Everything the player remembers between frames. */
interface Player {
  view: View;
  model: SceneModel;
  layout: Layout;
  /** The pose shown last (tween only, without cue offsets): the start of the next tween. */
  shown: Pose;
  from: Pose;
  to: Pose;
  t0: number;
  dur: number;
  /** Heights (scene units) by which an end's y is lifted during its flight, for thrown ends. */
  arcs: Record<string, number>;
  /** Highest transition id already played or deliberately skipped. */
  seen: number;
  active: Active[];
}

/** Whether the user asked for less motion. */
const reduced = () => typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;

/** Ends thrown through the air between two observations get an arc; keyed by pose key. */
function arcsBetween(prev: View, next: View): Record<string, number> {
  const arcs: Record<string, number> = {};
  const flipped = prev.rope.overBeam !== next.rope.overBeam;
  for (const e of next.rope.ends) {
    const was = prev.rope.ends.find((p) => p.end === e.end);
    if (!was) continue;
    const handed = (was.heldByYou !== e.heldByYou || was.heldByPartner !== e.heldByPartner) && was.place !== e.place;
    if (flipped) arcs[`${key.end(e.end)}.y`] = 70;
    else if (handed) arcs[`${key.end(e.end)}.y`] = 56;
  }
  return arcs;
}

/** Starts the next tween (and plays the transition's observation, once) when a new view arrives. */
function advance(st: Player, view: View, transition: GameTransition<Observation> | null, model: SceneModel, layout: Layout, now: number): void {
  const isNew = transition !== null && transition.id > st.seen;
  const fresh = isNew && transition.observation ? [transition.observation] : [];
  const snap = view.chamber !== st.view.chamber || fresh.some((c) => c.cue === "restarted");
  if (transition) st.seen = Math.max(st.seen, transition.id);
  st.arcs = snap ? {} : arcsBetween(st.view, view);
  st.from = snap ? model.pose : st.shown;
  st.to = model.pose;
  st.t0 = now;
  st.dur = view.rung !== st.view.rung ? 1800 : 650;
  if (snap) st.active = [];
  st.active.push(...fresh.map((cue) => ({ cue, t0: now })));
  st.view = view;
  st.model = model;
  st.layout = layout;
}

/** Computes the frame for time `now` and retires finished cues. */
function frameAt(st: Player, now: number): Frame {
  const slow = reduced() ? 0.4 : 1;
  const t = clamp((now - st.t0) / (st.dur * slow));
  const e = ease(t);
  const pose: Pose = {};
  for (const [k, v] of Object.entries(st.to)) {
    const from = st.from[k];
    pose[k] = from === undefined ? v : from + (v - from) * e;
  }
  for (const [k, h] of Object.entries(st.arcs)) if (k in pose) pose[k] -= h * bump(t) * (slow < 1 ? 0.5 : 1);
  st.shown = { ...pose };
  const fx = quiet();
  const ctx: Ctx = { pose, fx, model: st.model, layout: st.layout, view: st.view, amp: slow < 1 ? 0.4 : 1 };
  st.active = st.active.filter((a) => now - a.t0 < CUES[a.cue.cue].ms * slow);
  for (const a of st.active) CUES[a.cue.cue].run(a.cue, clamp((now - a.t0) / (CUES[a.cue.cue].ms * slow)), ctx);
  return { pose, fx, busy: t < 1 || st.active.length > 0 };
}

/**
 * Returns the pose and effects to draw now. Re-renders itself every animation frame while a tween
 * or cue is running and goes idle afterwards.
 */
export function useScenePlayer(view: View, transition: GameTransition<Observation> | null, model: SceneModel, layout: Layout): Frame {
  const ref = useRef<Player | null>(null);
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  const now = performance.now();
  if (ref.current === null) {
    ref.current = {
      view, model, layout, shown: model.pose, from: model.pose, to: model.pose, t0: now - 1e6, dur: 1,
      arcs: {}, seen: transition?.id ?? 0, active: []
    };
  } else if (ref.current.view !== view) {
    advance(ref.current, view, transition, model, layout, now);
  }
  const frame = frameAt(ref.current, now);
  useEffect(() => {
    if (!frame.busy) return;
    const id = requestAnimationFrame(() => redraw());
    return () => cancelAnimationFrame(id);
  });
  return frame;
}
