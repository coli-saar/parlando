/**
 * Intro film: loading and a train's run to the next station, from the reference run, in two shots composed for
 * the narration.
 *
 * The film follows one train: the engine that loads at Corning. The first shot shows what Freight does: the engine
 * rolls into the Corning yard and its boxcars are loaded with oranges, played at a high multiple of the real loading
 * time so that it fits. A single cut then leads to what Routing does: the same engine leaves with its car, runs the
 * line as a time-lapse and brakes into the next station, Bath, where the film ends. The cut stands for the hours
 * between (the other car is left behind). In the simulation this engine runs tail first and pushes its car ahead
 * of it; `introFrame` turns the picture around the engine so that it runs nose first with the car behind it, as a
 * viewer expects. Within each shot the camera glides on long eased moves alongside the
 * subject, and everything is a pure function of the film second, like the shots of the replay director, so the
 * player (which only reads `at` and `camera`) never has to smooth anything per frame and the picture is identical
 * at every frame rate.
 *
 * Owns: which stretch of the reference run each shot shows (`introPieces`), how the camera moves around it
 * (`LOADING_KEYS`, `RUN_KEYS`) and the film's length. The overlay's captions run on the narration clock and do not
 * read this file; the narration's sentences roughly fall into the film like this: the first two while the oranges
 * are loaded and the train leaves, the last as it arrives.
 * Contract: `introFilm` needs a timeline of the reference run (`INTRO_RUN`) and its geography; it returns a film of
 * two shots of kind `"intro"`, no captions and `needsAcknowledge` false.
 */
import type { Film, Piece, Shot } from "./director";
import { blur, clamp, consistSampler, makeClip, spline } from "./director";
import type { Geography, P3 } from "../scene/geography";
import type { Frame, Leg, Timeline } from "./timeline";

/** The engine that loads at `FROM`, and the engine whose leg from `FROM` to `TO` is shown. */
const LOADER = "E1";
const RUNNER = "E1";
const FROM = "corning";
const TO = "bath";
/** Camera path samples per film second (the path is a spline through the samples). */
const SAMPLE_RATE = 15;
/** Film seconds of the loading shot: the loading engine rolling in, and the oranges being loaded. */
const ARRIVE_SECONDS = 2, LOAD_SECONDS = 4;
/** Film seconds of the run shot: the train stands ready, the leg takes, and the picture holds after the arrival. */
const LEAD_SECONDS = 1, LEG_SECONDS = 20.5, HOLD_SECONDS = 2;
const LOADING_SECONDS = ARRIVE_SECONDS + LOAD_SECONDS;
const RUN_SECONDS = LEAD_SECONDS + LEG_SECONDS + HOLD_SECONDS;
/** Film length in seconds: the narration lasts about 30 s and ends with the arrival. */
export const INTRO_SECONDS = LOADING_SECONDS + RUN_SECONDS;
/** Simulated hours shown before the engine stops in the yard, before the departure and after the arrival. */
const ROLL_IN_HOURS = 0.09, LEAD_HOURS = 0.05, HOLD_HOURS = 0.06;
/** Lowest camera height above the terrain in metres, and the clearance the line of sight keeps above the terrain on its way to the train. */
const GROUND_CLEARANCE = 9;
const SIGHT_CLEARANCE = 6;
/** Seconds over which the followed point is smoothed (zero lag). */
const LOOK_SMOOTHING = 0.7;
/** Camera distance per metre of the subject's radius, so that the engine and its cars stay in the picture. */
const FRAMING = 2.6;

/**
 * The stretches of the run shown and how fast they play: film seconds `f0..f1` of a shot show simulated hours
 * `t0..t1`. The loading shot plays the arrival and then the whole loading op in `LOAD_SECONDS`; the run shot plays the
 * leg of `RUNNER` from `FROM` to `TO`, from its departure to its arrival, in `LEG_SECONDS` of film, so that the train moves at the
 * speed profile of the leg scaled in time. Each warp is linear inside a piece and smoothed by `makeClip` where
 * pieces meet.
 */
export function introPieces(tl: Timeline): { loading: Piece[]; run: Piece[] } {
  const leg = tl.legsByEngine.get(RUNNER)?.find((l: Leg) => l.from === FROM && l.to === TO);
  const load = tl.spans.find((s) => s.engine === LOADER && s.station === FROM && s.op.type === "load");
  if (!leg || !load) throw new Error(`The intro run has no leg of ${RUNNER} from ${FROM} to ${TO}, or no load of ${LOADER} at ${FROM}`);
  return {
    loading: [
      { f0: 0, f1: ARRIVE_SECONDS, t0: load.t0 - ROLL_IN_HOURS, t1: load.t0, fast: false },
      { f0: ARRIVE_SECONDS, f1: LOADING_SECONDS, t0: load.t0, t1: load.t1 + 0.02, fast: false }
    ],
    run: [
      { f0: 0, f1: LEAD_SECONDS, t0: leg.tDepart - LEAD_HOURS, t1: leg.tDepart, fast: false },
      { f0: LEAD_SECONDS, f1: LEAD_SECONDS + LEG_SECONDS, t0: leg.tDepart, t1: leg.tArrive, fast: false },
      { f0: LEAD_SECONDS + LEG_SECONDS, f1: RUN_SECONDS, t0: leg.tArrive, t1: leg.tArrive + HOLD_HOURS, fast: false }
    ]
  };
}

/** A camera key: at film second `f` of a shot, `dist` metres from the followed point at `az` radians around it, `el` radians above the horizon. */
interface Key { f: number; az: number; el: number; dist: number; fov: number }

/** The loading shot: a slow orbit that closes in on the loading cars. */
const LOADING_KEYS: Key[] = [
  { f: 0, az: 3.3, el: 0.5, dist: 90, fov: 0.7 },
  { f: LOADING_SECONDS, az: 3.8, el: 0.55, dist: 72, fov: 0.7 }
];
/** The run shot: a slow orbit from the departure side round to the arrival, low enough to keep the train big. */
const RUN_KEYS: Key[] = [
  { f: 0, az: 3.5, el: 0.45, dist: 70, fov: 0.7 },
  { f: 8, az: 3.9, el: 0.5, dist: 90, fov: 0.7 },
  { f: 18, az: 4.3, el: 0.55, dist: 95, fov: 0.7 },
  { f: RUN_SECONDS, az: 4.8, el: 0.5, dist: 80, fov: 0.7 }
];

/** Interpolates one key field at film second `f` with smoothstep easing between neighbouring keys (zero speed at every key). */
function keyed(keys: Key[], get: (k: Key) => number, f: number): number {
  const found = keys.findIndex((_, j) => f < keys[j + 1]?.f);
  const i = found < 0 ? keys.length - 1 : found;
  const a = keys[i], b = keys[Math.min(i + 1, keys.length - 1)];
  const u = b.f > a.f ? clamp((f - a.f) / (b.f - a.f), 0, 1) : 1;
  const e = u * u * (3 - 2 * u);
  return get(a) + (get(b) - get(a)) * e;
}

/** Whether the straight line from the camera to the train passes above the terrain with `SIGHT_CLEARANCE` to spare (the last metres at the train itself are not checked). */
function sightClear(geo: Geography, from: P3, to: P3): boolean {
  const n = 24;
  for (let i = 0; i <= n * 0.85; i++) {
    const u = i / n, x = from.x + (to.x - from.x) * u, y = from.y + (to.y - from.y) * u, z = from.z + (to.z - from.z) * u;
    if (y < geo.groundHeight(x, z) + SIGHT_CLEARANCE * (1 - u)) return false;
  }
  return true;
}

/**
 * The frame as the intro shows it: the film's engine always nose first, with its cars behind it.
 *
 * In the simulation the engine may run tail first and push its cars ahead of it (the engine that loads at Corning
 * leaves for Bath that way, which a viewer takes for an engine running backwards). The intro shows the same
 * journey of the same train, only turned around the engine: the engine's heading is reversed and each car it
 * hauls is mirrored through the engine's centre, so that it stands behind it on the same line.
 */
export function introFrame(frame: Frame): Frame {
  const e = frame.engines.find((x) => x.id === RUNNER);
  if (!e || e.lead === 1) return frame;
  const hauled = new Set(e.cars);
  return {
    ...frame,
    engines: frame.engines.map((x) => (x === e ? { ...x, lead: 1 as const, yaw: x.yaw + Math.PI } : x)),
    cars: frame.cars.map((c) => hauled.has(c.id)
      ? { ...c, pos: { x: 2 * e.pos.x - c.pos.x, y: 2 * e.pos.y - c.pos.y, z: 2 * e.pos.z - c.pos.z }, yaw: c.yaw + Math.PI }
      : c)
  };
}

/** Builds one shot: the time warp of `pieces` and a camera that follows the engine's group along `keys`. */
function buildShot(tl: Timeline, geo: Geography, engine: string, pieces: Piece[], keys: Key[]): Shot {
  const seconds = pieces[pieces.length - 1].f1;
  const clip = makeClip(pieces);
  const n = Math.ceil(seconds * SAMPLE_RATE);
  const dt = seconds / n;
  const pad = Math.ceil(3 / dt);
  const sec = (s: number) => Math.max(0, Math.round(s / dt));
  const frames = Array.from({ length: n + 2 * pad + 1 }, (_, j) => introFrame(tl.evaluate(clip.at((j - pad) * dt).t)));
  // The subject is the engine with the cars it hauls and the cars its op works on, as in the replay films; the
  // camera looks at the middle of that group and keeps its whole radius in frame.
  const subjects = frames.map(consistSampler(tl, engine));
  const look = {
    x: blur(subjects.map((q) => q.centre.x), sec(LOOK_SMOOTHING)),
    y: blur(subjects.map((q) => q.centre.y), sec(LOOK_SMOOTHING)),
    z: blur(subjects.map((q) => q.centre.z), sec(LOOK_SMOOTHING))
  };
  const radius = blur(subjects.map((q) => q.R), sec(LOOK_SMOOTHING));
  // The camera sits `dist` metres from the followed point at `az` and `el`. Where hills would hide the train from there,
  // it is lifted; the lift is spread over a few seconds (widened first, so that smoothing never lowers it below what
  // the hills demand) and the camera rises and sinks gently.
  const frameOf = (j: number) => {
    const f = (j - pad) * dt;
    return { az: keyed(keys, (k) => k.az, f), el: keyed(keys, (k) => k.el, f), dist: Math.max(keyed(keys, (k) => k.dist, f), FRAMING * radius[j] + 30) };
  };
  const place = (j: number, az: number, el: number, dist: number): P3 => ({
    x: look.x[j] + Math.sin(az) * Math.cos(el) * dist, y: look.y[j] + Math.sin(el) * dist, z: look.z[j] + Math.cos(az) * Math.cos(el) * dist
  });
  const lift = look.x.map((_, j) => {
    const { az, el, dist } = frameOf(j);
    const target = { x: look.x[j], y: look.y[j], z: look.z[j] };
    let extra = 0;
    while (extra < 0.7 && !sightClear(geo, place(j, az, el + extra, dist), target)) extra += 0.03;
    return extra;
  });
  const widened = lift.map((_, j) => Math.max(...lift.slice(Math.max(0, j - sec(1.5)), j + sec(1.5) + 1)));
  const lifted = blur(widened, sec(1));
  const placed = look.x.map((_, j) => {
    const { az, el, dist } = frameOf(j);
    const p = place(j, az, el + lifted[j], dist);
    return { x: p.x, y: Math.max(p.y, geo.groundHeight(p.x, p.z) + GROUND_CLEARANCE), z: p.z };
  });
  // The terrain floor may lift the camera in steps; spread it over a few seconds so it rises and sinks gently.
  const ys = blur(placed.map((p) => p.y), sec(1.5));
  const floor = placed.map((p, j) => Math.max(ys[j], geo.groundHeight(p.x, p.z) + GROUND_CLEARANCE));
  const cam = { x: blur(placed.map((p) => p.x), sec(0.5)), y: blur(floor, sec(0.5)), z: blur(placed.map((p) => p.z), sec(0.5)) };
  const at = (g: number[], f: number) => spline(g, f / dt + pad);
  return {
    kind: "intro", duration: seconds, t0: pieces[0].t0, t1: pieces[pieces.length - 1].t1, engine, captions: [],
    at: (f) => clip.at(clamp(f, 0, seconds)),
    camera: (f) => ({
      pos: { x: at(cam.x, f), y: at(cam.y, f), z: at(cam.z, f) },
      target: { x: at(look.x, f), y: at(look.y, f), z: at(look.z, f) },
      fov: keyed(keys, (k) => k.fov, f)
    })
  };
}

/** Builds the intro film for the reference run. */
export function introFilm(tl: Timeline, geo: Geography): Film {
  const { loading, run } = introPieces(tl);
  return { shots: [buildShot(tl, geo, LOADER, loading, LOADING_KEYS), buildShot(tl, geo, RUNNER, run, RUN_KEYS)], duration: INTRO_SECONDS, needsAcknowledge: false };
}
