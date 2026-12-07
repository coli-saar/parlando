/**
 * Invariants of the intro film: two calm shots, loading and then a train's run to the next station.
 *
 * The film is sampled at 60 fps through its pure functions, with no Babylon scene, exactly as a fast display would draw
 * it. The tests demand what makes the film tell its story (the loading engine stands in the Corning yard while the
 * load op runs; the same engine stands at Corning, runs the line nose first with its car behind it and ends standing
 * at Bath) and what makes it calm: one cut only, monotone clocks, a camera that glides with its subject without
 * jerks and keeps it in the central picture, ground clearance, a line of sight over the hills, and no vehicle faster
 * than the time-lapse speed of the line. Contract: they read only `introFilm`, the timeline and the geography.
 */
import { describe, expect, it } from "vitest";
import type { LastRun, View } from "../../game";
import { Geography } from "../../scene/geography";
import { INTRO_ENGINE, INTRO_SECONDS, introFilm } from "../intro";
import { Timeline } from "../timeline";
import introRun from "../../../../../server/examples/intro-run.json";
import planning from "../../../../../server/examples/view-freight-planning.json";

const FPS = 60;
const view = planning as unknown as View;
const run = introRun as unknown as LastRun;
const geo = new Geography(view.map);
const tl = new Timeline(run.actual, geo, run.actual.initial.engines.map((e) => e.id), [INTRO_ENGINE]);
const film = introFilm(tl, geo);
const [loadingShot, runShot] = film.shots;
const dt = 1 / FPS;
const sample = (shot: (typeof film.shots)[number], index: number) =>
  Array.from({ length: Math.floor(shot.duration * FPS) + 1 }, (_, i) => {
    const f = i * dt;
    return { f, ...shot.at(f), cam: shot.camera(f), world: tl.evaluate(shot.at(f).t), index };
  });
const loading = sample(loadingShot, 0), running = sample(runShot, 1);
const all = [...loading, ...running];
type Frame = (typeof all)[number];
const dist = (a: { x: number; y: number; z: number }, b: { x: number; y: number; z: number }) => Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z);
const engineOf = (fr: Frame, id: string) => fr.world.engines.find((x) => x.id === id)!;
const site = (id: string) => geo.stations.get(id)!;
const near = (p: { x: number; z: number }, id: string) => Math.hypot(p.x - site(id).x, p.z - site(id).z);

describe("intro film", () => {
  it("is two shots of the stated length with nothing to acknowledge", () => {
    expect(film.shots).toHaveLength(2);
    expect(film.shots.every((s) => s.kind === "intro")).toBe(true);
    expect(loadingShot.duration + runShot.duration).toBeCloseTo(INTRO_SECONDS, 6);
    expect(film.duration).toBe(INTRO_SECONDS);
    expect(film.needsAcknowledge).toBe(false);
  });

  it("runs both clocks forward without a jump", () => {
    for (const shot of [loading, running]) for (let i = 1; i < shot.length; i++) expect(shot[i].t).toBeGreaterThanOrEqual(shot[i - 1].t);
  });

  it("shows the oranges being loaded in the Corning yard, the same engine that then runs", () => {
    expect(near(engineOf(loading[0], "E1").pos, "corning")).toBeLessThan(400);
    const last = loading[loading.length - 1];
    expect(near(engineOf(last, "E1").pos, "corning")).toBeLessThan(120);
    const loadingFrames = loading.filter((fr) => fr.world.work.some((w) => w.op.type === "load" && w.station === "corning"));
    // The load op runs through most of the shot, and the cars fill while it does.
    expect(loadingFrames.length / loading.length).toBeGreaterThan(0.5);
    const fills = loadingFrames.flatMap((fr) => fr.world.cars.filter((c) => c.gauge).map((c) => c.gauge!.fill));
    expect(Math.max(...fills)).toBeGreaterThan(0.9);
    // A viewer has time to take in a progress rather than a flicker: the fill grows steadily over at least 3 s.
    expect(loadingFrames.length / FPS).toBeGreaterThan(3);
  });

  it("shows a whole run: standing at Corning, nose first with its cars behind it, standing at Bath at the end", () => {
    const first = running[0], last = running[running.length - 1];
    expect(near(engineOf(first, "E1").pos, "corning")).toBeLessThan(120);
    expect(near(engineOf(last, "E1").pos, "bath")).toBeLessThan(120);
    expect(dist(engineOf(last, "E1").pos, engineOf(running[running.length - 1 - FPS], "E1").pos)).toBeLessThan(1);
    expect(dist(engineOf(running[FPS / 2], "E1").pos, engineOf(first, "E1").pos)).toBeLessThan(1);
    for (const k of [0.3, 0.5, 0.7].map((u) => Math.floor(running.length * u))) {
      const a = engineOf(running[k], "E1"), b = engineOf(running[k + 1], "E1");
      const mx = b.pos.x - a.pos.x, mz = b.pos.z - a.pos.z, ml = Math.hypot(mx, mz);
      // The engine's heading is the direction of travel, and its cars  are behind it.
      expect(Math.sin(a.yaw) * mx / ml + Math.cos(a.yaw) * mz / ml).toBeGreaterThan(0.99);
      const cars = running[k].world.cars.filter((c) => dist(c.pos, a.pos) < 60);
      expect(cars.length).toBeGreaterThanOrEqual(1);
      for (const c of cars) expect(((c.pos.x - a.pos.x) * mx + (c.pos.z - a.pos.z) * mz) / ml).toBeLessThan(0);
    }
    expect(last.t).toBeGreaterThan(6.9);
  });

  it("hauls the same two boxcars before and after the cut, each standing on the rails", () => {
    const hauled = (fr: Frame) => [...engineOf(fr, "E1").cars].sort();
    expect(hauled(loading[0])).toEqual([3, 4]);
    expect(hauled(loading[loading.length - 1])).toEqual([3, 4]);
    expect(hauled(running[0])).toEqual([3, 4]);
    expect(hauled(running[running.length - 1])).toEqual([3, 4]);
    // The train follows the bends car by car: every coupled car stands on its own track address, and heads the way the rails
    // run there (within a few degrees).
    let worstOff = 0, worstYaw = 0;
    for (const fr of [...loading, ...running].filter((_, i) => i % 6 === 0)) {
      for (const c of fr.world.cars.filter((x) => x.coupledTo === "E1")) {
        const at = geo.track(c.track).at(c.s);
        worstOff = Math.max(worstOff, Math.hypot(at.p.x - c.pos.x, at.p.z - c.pos.z));
        const along = Math.abs(((c.yaw - at.yaw) % Math.PI + Math.PI) % Math.PI);
        worstYaw = Math.max(worstYaw, Math.min(along, Math.PI - along));
      }
    }
    expect(worstOff).toBeLessThan(0.05);
    expect(worstYaw).toBeLessThan((3 * Math.PI) / 180);
  });

  it("moves the camera smoothly with its subject, with no jump at any frame of a shot", () => {
    for (const [shot, id] of [[loading, "E1"], [running, "E1"]] as const) {
      let maxSpeed = 0, maxAccel = 0, maxYaw = 0, maxTarget = 0, fastest = 0;
      for (let i = 2; i < shot.length; i++) {
        const [a, b, c] = [shot[i - 2].cam, shot[i - 1].cam, shot[i].cam];
        const v1 = dist(a.pos, b.pos) / dt, v2 = dist(b.pos, c.pos) / dt;
        maxSpeed = Math.max(maxSpeed, v2);
        maxAccel = Math.max(maxAccel, Math.abs(v2 - v1) / dt);
        maxTarget = Math.max(maxTarget, dist(b.target, c.target) / dt);
        const yaw = (p: typeof a) => Math.atan2(p.target.x - p.pos.x, p.target.z - p.pos.z);
        const turn = ((yaw(c) - yaw(b) + Math.PI) % (2 * Math.PI)) - Math.PI;
        maxYaw = Math.max(maxYaw, Math.abs(turn) / dt);
        fastest = Math.max(fastest, dist(engineOf(shot[i], id).pos, engineOf(shot[i - 1], id).pos) / dt);
      }
      // The camera moves with the train: never faster than it (and slowly where it stands), and its speed changes gently.
      expect(maxSpeed).toBeLessThan(Math.max(fastest * 1.15, 12));
      expect(maxTarget).toBeLessThan(Math.max(fastest * 1.15, 12));
      expect(maxAccel).toBeLessThan(25);
      expect((maxYaw * 180) / Math.PI).toBeLessThan(8);
    }
  });

  it("keeps the camera clear of the ground and the hills out of the line of sight", () => {
    for (const { cam } of all) expect(cam.pos.y - geo.groundHeight(cam.pos.x, cam.pos.z)).toBeGreaterThan(5);
    let blocked = 0;
    for (const { cam } of all) {
      for (let k = 1; k <= 20; k++) {
        const u = k / 25;
        const x = cam.pos.x + (cam.target.x - cam.pos.x) * u, z = cam.pos.z + (cam.target.z - cam.pos.z) * u, y = cam.pos.y + (cam.target.y - cam.pos.y) * u;
        if (y < geo.groundHeight(x, z)) { blocked++; break; }
      }
    }
    expect(blocked / all.length).toBeLessThan(0.02);
  });

  it("keeps the followed engine in the central picture in every frame", () => {
    let inside = 0;
    for (const fr of all) {
      const { cam } = fr;
      const e = engineOf(fr, fr.index === 0 ? "E1" : "E1").pos;
      const fwd = { x: cam.target.x - cam.pos.x, y: cam.target.y - cam.pos.y, z: cam.target.z - cam.pos.z };
      const len = Math.hypot(fwd.x, fwd.y, fwd.z);
      const f = { x: fwd.x / len, y: fwd.y / len, z: fwd.z / len };
      const r = { x: f.z, z: -f.x }, rl = Math.hypot(r.x, r.z);
      const d = { x: e.x - cam.pos.x, y: e.y - cam.pos.y, z: e.z - cam.pos.z };
      const depth = d.x * f.x + d.y * f.y + d.z * f.z, tan = Math.tan(cam.fov / 2);
      const nx = ((d.x * r.x + d.z * r.z) / rl) / (depth * tan * (16 / 9));
      const up = { x: -f.y * r.z / rl, y: (f.x * r.z - f.z * r.x) / rl, z: f.y * r.x / rl };
      const ny = (d.x * up.x + d.y * up.y + d.z * up.z) / (depth * tan);
      if (depth > 0 && Math.abs(nx) < 0.6 && Math.abs(ny) < 0.6) inside++;
    }
    expect(inside / all.length).toBe(1);
  });

  it("shows the line at a time-lapse speed that stays below 90 m/s and never jerks", () => {
    let fastest = 0, maxAccel = 0, previous = 0;
    for (let i = 1; i < running.length; i++) {
      const v = dist(engineOf(running[i], "E1").pos, engineOf(running[i - 1], "E1").pos) / dt;
      fastest = Math.max(fastest, v);
      if (i > 1) maxAccel = Math.max(maxAccel, Math.abs(v - previous) / dt);
      previous = v;
    }
    expect(fastest).toBeLessThan(90);
    expect(maxAccel).toBeLessThan(40);
  });
});
