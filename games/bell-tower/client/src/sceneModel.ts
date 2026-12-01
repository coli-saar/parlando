/**
 * Turns one observation into a numeric pose, discrete scene structure and clickable hotspots.
 *
 * This module owns every geometry decision that depends on game state: which lane of a place each
 * figure, rope end, load and coil occupies, where the rope tags hang, which places stay fogged,
 * and which scene object a server action `target` belongs to. It relies on a `Layout` for fixed
 * coordinates and on the server listing only legal actions, so it never decides legality.
 *
 * The result has two halves. The `pose` is a flat record of numbers (positions, wheel angle, fog
 * opacity) that `motion.ts` interpolates between successive observations. Everything else
 * (who holds which end, what is tied to what, which hotspots exist) is discrete and is taken from
 * the newest observation at once. `Scene.tsx` draws from an interpolated pose plus this structure.
 */
import type { EndId, EndView, LoadKey, PlaceKey, PostView, Tie, View } from "./game";
import type { Layout, Pt, Rect } from "./layouts";

/** Wheel angle in degrees once the bell has rung: swung over, where it stays. */
export const WHEEL_SWUNG = 90;
/** Distance from a hanging hand grip down to the feet of a figure. */
export const HANG_DROP = 46;
/** Height of a standing figure's hand above its feet while it holds a rope end. */
const GRIP_HEIGHT = 28;
/** Height at which a free rope end over the beam dangles within reach above its floor. */
const DANGLE_HEIGHT = 58;
/** Half the height of each load glyph; a load rests with its centre this far above the floor. */
export const LOAD_HALF: Record<LoadKey, number> = { sandbag: 9, crate: 16 };
/** Distance from a rope end's knot down to the centre of the load tied to it. */
const loadDrop = (load: LoadKey) => LOAD_HALF[load] + 8;

/** The two players, as the viewer names them. */
export type Who = "you" | "partner";

/** A flat record of animatable numbers; see the key scheme in `buildModel`. */
export type Pose = Record<string, number>;

/** A player drawn in the scene and the rope ends the player holds (or hangs on). */
export interface FigureModel { who: Who; grips: EndId[]; hungOn: EndId | null }
/** A visible rope end with its knot target and who touches it. */
export interface EndModel { end: EndId; place: PlaceKey; tie: Tie | null; heldBy: Who[]; hungBy: Who[] }
export interface LoadModel { load: LoadKey; tiedTo: EndId | null }
export interface PostSpot { view: PostView; base: Pt }

/** A clickable region and the server action targets it stands for. */
export interface Hotspot { id: string; targets: string[]; rect: Rect; kind: "place" | "object" }

export interface SceneModel {
  pose: Pose;
  figures: FigureModel[];
  ends: EndModel[];
  loads: LoadModel[];
  /** True while both ends lie together and untouched, drawn as one coil. */
  coilForms: boolean;
  posts: PostSpot[];
  /** Places about which the observation reports nothing. */
  fogged: PlaceKey[];
  /** The rope end whose place the viewer cannot see, when exactly one is missing from the view. */
  hiddenEnd: EndId | null;
  hotspots: Hotspot[];
}

/** Pose keys. Collected here so producers and consumers cannot drift apart. */
export const key = {
  x: (id: string) => `${id}.x`,
  y: (id: string) => `${id}.y`,
  end: (e: EndId) => `end${e}`,
  load: (l: LoadKey) => `load.${l}`,
  fog: (p: PlaceKey) => `fog.${p}`
} as const;

/** A rectangle of the given size centred on a point. */
function around(p: Pt, w: number, h: number): Rect {
  return { x: p.x - w / 2, y: p.y - h / 2, w, h };
}

/** Rotates an offset by `degrees` about the origin. */
function rotate(p: Pt, degrees: number): Pt {
  const a = (degrees * Math.PI) / 180;
  return { x: p.x * Math.cos(a) - p.y * Math.sin(a), y: p.x * Math.sin(a) + p.y * Math.cos(a) };
}

/** Where the wheel's rim ring sits when the wheel is turned by `degrees`. */
export function rimPoint(layout: Layout, degrees: number): Pt | null {
  const wheel = layout.wheel;
  if (!wheel) return null;
  const off = rotate(wheel.rim, degrees);
  return { x: wheel.c.x + off.x, y: wheel.c.y + off.y };
}

/** Even horizontal spacing of `count` items across a place, returning the x of item `index`. */
function lane(x0: number, x1: number, index: number, count: number): number {
  return x0 + ((index + 1) * (x1 - x0)) / (count + 1);
}

/**
 * Places the observation's figures, rope, loads and fixtures in the layout's coordinates.
 *
 * Pose keys: `<who>.x/.y` are a figure's feet and `<who>.hang` is 1 while hanging; `end<n>.x/.y`
 * the knot of a rope end and `end<n>.w` its blend towards the wheel's rim ring; `coil.x/.y` the
 * coil; `over` is 1 while the rope runs over the beam; `load.<name>.x/.y` a load's centre; `wheel` the wheel angle; `fog.<place>` the fog opacity.
 */
export function buildModel(view: View, layout: Layout): SceneModel {
  const { rope, partner } = view;
  const over = rope.overBeam;
  const ends = rope.ends;
  const holdersOf = (e: EndView): Who[] => [...(e.heldByYou ? ["you" as const] : []), ...(e.heldByPartner ? ["partner" as const] : [])];
  const hangersOf = (e: EndView): Who[] => [...(view.hanging === e.end ? ["you" as const] : []), ...(partner?.hanging === e.end ? ["partner" as const] : [])];
  const endModels: EndModel[] = ends.map((e) => ({ end: e.end, place: e.place, tie: e.tie, heldBy: holdersOf(e), hungBy: hangersOf(e) }));
  const standingHolds = (e: EndModel) => e.hungBy.length === 0 && e.heldBy.length > 0;
  const fixtureTie = (t: Tie | null) => t === "farRing" || t === "nearRing" || t === "wheel";
  const loadTie = (t: Tie | null): LoadKey | null => (t === "sandbag" || t === "crate" ? t : null);
  const coilForms = !over && ends.length === 2 && ends[0].place === ends[1].place
    && endModels.every((e) => e.tie === null && e.heldBy.length === 0);
  const wheelAngle = view.rung ? WHEEL_SWUNG : 0;

  // Everything resting on a place's floor, in a fixed order so lanes stay stable.
  const items: { key: string; place: PlaceKey }[] = [];
  if (view.hanging === null) items.push({ key: "you", place: view.place });
  if (partner && partner.hanging === null) items.push({ key: "partner", place: partner.place });
  if (coilForms) items.push({ key: "coil", place: ends[0].place });
  else for (const e of [...endModels].sort((a, b) => a.end - b.end)) {
    if (!fixtureTie(e.tie) && !standingHolds(e)) items.push({ key: `end${e.end}`, place: e.place });
  }
  for (const l of [...view.loads].sort((a, b) => a.load.localeCompare(b.load))) {
    if (l.tiedTo === null) items.push({ key: l.load, place: l.place });
  }
  const laneOf = (id: string): Pt | null => {
    const item = items.find((s) => s.key === id);
    const spec = item && layout.places[item.place];
    if (!item || !spec) return null;
    const mates = items.filter((s) => s.place === item.place);
    return { x: lane(spec.x0, spec.x1, mates.indexOf(item), mates.length), y: spec.y };
  };
  const centreOf = (p: PlaceKey): Pt => {
    const spec = layout.places[p];
    return spec ? { x: (spec.x0 + spec.x1) / 2, y: spec.y } : { x: 400, y: 450 };
  };

  // Standing figures first, then the ends they hold, then figures hanging from ends.
  const pose: Pose = {};
  const feet: Partial<Record<Who, Pt>> = {};
  if (view.hanging === null) feet.you = laneOf("you") ?? centreOf(view.place);
  if (partner && partner.hanging === null) feet.partner = laneOf("partner") ?? centreOf(partner.place);

  const tags = new Map<EndId, Pt & { w: number }>();
  for (const e of endModels) {
    if (standingHolds(e)) continue;
    const floor = coilForms ? laneOf("coil") : laneOf(`end${e.end}`);
    const home = floor ?? centreOf(e.place);
    const hung = e.hungBy.length > 0;
    let tag: Pt & { w: number };
    if (e.tie === "farRing" && layout.ring) tag = { ...layout.ring, w: 0 };
    else if (e.tie === "nearRing" && layout.nearRing) tag = { ...layout.nearRing, w: 0 };
    else if (e.tie === "wheel") tag = { x: home.x, y: home.y - 20, w: 1 };
    else if (loadTie(e.tie) && !hung) tag = { x: home.x, y: home.y - 2 * LOAD_HALF[loadTie(e.tie)!] - 8, w: 0 };
    else if (coilForms) tag = { x: home.x, y: home.y - 8, w: 0 };
    else if (!over) tag = { x: home.x, y: home.y - 6, w: 0 };
    else if (hung) tag = { x: (layout.hangX?.[e.place] ?? home.x) + (layout.hangX?.[e.place] !== undefined ? (e.end === 0 ? -14 : 14) : 0), y: home.y - DANGLE_HEIGHT, w: 0 };
    else if (e.place === layout.beam.top) tag = { x: home.x, y: home.y - 20, w: 0 };
    else tag = { x: home.x, y: home.y - DANGLE_HEIGHT, w: 0 };
    tags.set(e.end, tag);
  }
  for (const who of ["you", "partner"] as const) {
    const f = feet[who];
    if (!f) continue;
    const mine = endModels.filter((e) => standingHolds(e) && e.heldBy[0] === who);
    const sign = over && layout.beam.anchor.x < f.x ? -1 : 1;
    mine.sort((a, b) => a.end - b.end).forEach((e, i) => {
      tags.set(e.end, mine.length === 2
        ? { x: f.x + (i === 0 ? -11 : 11), y: f.y - 24, w: 0 }
        : { x: f.x + sign * 14, y: f.y - GRIP_HEIGHT, w: 0 });
    });
  }
  const hungFeet = (who: Who, end: EndId | null): Pt | null => {
    const tag = end === null ? null : tags.get(end);
    if (!tag) return null;
    const both = endModels.find((e) => e.end === end)?.hungBy.length === 2;
    return { x: tag.x + (both ? (who === "you" ? -8 : 8) : 0), y: tag.y + HANG_DROP };
  };
  if (view.hanging !== null) feet.you = hungFeet("you", view.hanging) ?? centreOf(view.place);
  if (partner && partner.hanging !== null) feet.partner = hungFeet("partner", partner.hanging) ?? centreOf(partner.place);

  const figures: FigureModel[] = [];
  const gripsOf = (who: Who) => endModels.filter((e) => e.heldBy.includes(who) || e.hungBy.includes(who)).map((e) => e.end);
  figures.push({ who: "you", grips: gripsOf("you"), hungOn: view.hanging });
  if (partner && feet.partner) figures.push({ who: "partner", grips: gripsOf("partner"), hungOn: partner.hanging });
  for (const f of figures) {
    const p = feet[f.who] ?? centreOf(view.place);
    pose[key.x(f.who)] = p.x;
    pose[key.y(f.who)] = p.y;
    pose[`${f.who}.hang`] = f.hungOn === null ? 0 : 1;
  }
  for (const [e, tag] of tags) {
    pose[key.x(key.end(e))] = tag.x;
    pose[key.y(key.end(e))] = tag.y;
    pose[`${key.end(e)}.w`] = tag.w;
  }
  const coil = coilForms ? laneOf("coil") : null;
  if (coil) { pose["coil.x"] = coil.x; pose["coil.y"] = coil.y - 8; }

  const loads: LoadModel[] = [];
  for (const l of view.loads) {
    const tag = l.tiedTo === null ? null : tags.get(l.tiedTo);
    const floorY = layout.places[l.place]?.y ?? 450;
    const hung = endModels.find((e) => e.end === l.tiedTo)?.hungBy.length ? 18 : 0;
    const at = tag
      ? { x: tag.x + hung, y: Math.min(tag.y + loadDrop(l.load), floorY - LOAD_HALF[l.load]) }
      : (() => { const f = laneOf(l.load); return f ? { x: f.x, y: f.y - LOAD_HALF[l.load] } : null; })();
    if (!at) continue;
    loads.push({ load: l.load, tiedTo: l.tiedTo });
    pose[key.x(key.load(l.load))] = at.x;
    pose[key.y(key.load(l.load))] = at.y;
  }

  const railing = layout.railing?.rect;
  const posts: PostSpot[] = railing
    ? view.posts.map((p, i) => ({
        view: p,
        base: { x: railing.x + ((i + 1) * railing.w) / (view.posts.length + 1), y: railing.y + railing.h - 24 }
      }))
    : [];

  // The server states what the viewer sees: full sight is clear, a glimpse is hazy, the rest fogged.
  const clear = new Set<PlaceKey>(view.visible);
  const hazy = new Set<PlaceKey>(view.glimpsed);
  const fogged = (Object.keys(layout.places) as PlaceKey[]).filter((p) => !clear.has(p) && !hazy.has(p));
  for (const p of Object.keys(layout.places) as PlaceKey[]) {
    pose[key.fog(p)] = view.rung || clear.has(p) ? 0 : hazy.has(p) ? 0.45 : 1;
  }
  if (layout.wheel) pose.wheel = wheelAngle;
  pose.over = over ? 1 : 0;
  const hiddenEnd = ends.length === 1 ? ((1 - ends[0].end) as EndId) : null;

  // Hotspots, from the broadest (places) to the smallest so later ones sit on top.
  const hotspots: Hotspot[] = [];
  const add = (id: string, targets: string[], rect: Rect, kind: Hotspot["kind"] = "object") => hotspots.push({ id, targets, rect, kind });
  for (const [k, spec] of Object.entries(layout.places)) {
    add(`place:${k}`, [`place:${k}`], { x: spec.x0 - 10, y: spec.y - 70, w: spec.x1 - spec.x0 + 20, h: 84 }, "place");
  }
  add("beam", ["beam"], layout.beam.rect);
  if (layout.ladder) add("ladder", ["ladder"], layout.ladder);
  if (layout.gap) add("gap", ["gap"], layout.gap);
  if (layout.exit) add("exit", ["exit"], layout.exit);
  if (layout.ring) add("ring", ["ring"], around(layout.ring, 40, 40));
  if (layout.wheel) add("wheel", ["wheel"], around(layout.wheel.c, layout.wheel.r * 2 + 10, layout.wheel.r * 2 + 10));
  for (const p of posts) add(`post:${p.view.index}`, [`post:${p.view.index}`], around({ x: p.base.x, y: p.base.y - 28 }, 30, 86));
  for (const l of loads) {
    const size = l.load === "crate" ? 44 : 34;
    add(l.load, [l.load], around({ x: pose[key.x(key.load(l.load))], y: pose[key.y(key.load(l.load))] }, size, size));
  }
  if (coil) add("coil", ["rope", "end:0", "end:1"], around({ x: coil.x, y: coil.y - 8 }, 44, 30));
  else for (const e of endModels) {
    const tag = tags.get(e.end);
    if (!tag) continue;
    const hanger = e.hungBy[0];
    const foot = hanger ? (hungFeet(hanger, e.end) ?? tag) : tag;
    add(`end:${e.end}`, [`end:${e.end}`], { x: tag.x - 16, y: tag.y - 16, w: 32, h: foot.y - tag.y + 32 });
  }
  const you = feet.you ?? centreOf(view.place);
  add("self", ["self"], around({ x: you.x, y: you.y - 22 }, 30, 56));

  return { pose, figures, ends: endModels, loads, coilForms, posts, fogged, hiddenEnd, hotspots };
}
