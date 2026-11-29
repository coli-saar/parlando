/** Participant-visible JSON from the authoritative Rust game (`src/lib.rs`). */
export type PlaceKey =
  | "floor" | "loft"
  | "hall" | "beamFoot" | "nearGallery" | "farGallery"
  | "ledge" | "frame";

/** Rope end number: 0 is the red tag, 1 the white tag. */
export type EndId = 0 | 1;
export type LoadKey = "sandbag" | "crate";
export type Tie = "sandbag" | "crate" | "farRing" | "nearRing" | "wheel";

/** Every action the server may list; the client only echoes ones it was given. */
export type Action =
  | { type: "walk"; to: PlaceKey }
  | { type: "pickUp" | "throwOver" | "stand" | "letGo" | "haul" | "takeDown" | "slideDown"
        | "cross" | "climb" | "jump" | "goOn" | "restart" }
  | { type: "throwTo" | "grab" | "hang" | "untie" | "tieWheel" | "tieRing"; end: EndId }
  | { type: "tieLoad"; end: EndId; load: LoadKey }
  | { type: "tiePost"; end: EndId; post: number };

/**
 * A legal action. `label` is for assistive technology only (never displayed); `target` names
 * the scene object the action belongs to: `self`, `ladder`, `beam`, `gap`, `exit`, `wheel`,
 * `ring`, `restart`, `rope`, `end:0`, `end:1`, `sandbag`, `crate`, `post:<n>` or `place:<key>`.
 */
export interface Choice {
  action: Action;
  label: string;
  target: string;
}

/** The viewer's partner as seen from the viewer's place. */
export interface PartnerView {
  place: PlaceKey;
  hanging: EndId | null;
  holding: EndId[];
}

export interface EndView {
  end: EndId;
  place: PlaceKey;
  tie: Tie | null;
  heldByYou: boolean;
  heldByPartner: boolean;
}

export interface RopeView {
  overBeam: boolean;
  up: EndId | null;
  ends: EndView[];
}

export interface LoadView {
  load: LoadKey;
  place: PlaceKey;
  tiedTo: EndId | null;
}

/** The carving or fitting that distinguishes a railing post. */
export type Feature = "lanternHook" | "carvedGull" | "ironBand";

/** A railing post, listed left to right from the viewer's side; `index` is the server's post id. */
export interface PostView {
  index: number;
  feature: Feature;
  ring: boolean;
}

/** Transient outcomes that leave no lasting trace in the scene. */
export type CueKind =
  | "taut" | "inched" | "heldFast" | "ranOff" | "creaked" | "rang" | "ropeShort" | "tooHeavy"
  | "tugged" | "knotSlipped" | "knotCaught" | "ladderSnapped" | "balked" | "climbedOn" | "restarted";

/**
 * What a player perceives of one accepted action: a trace-less outcome, delivered as the
 * transition's observation. It reaches a player who can see where it happened, or everybody
 * when `place` is null. Lasting changes are never observed; they show up in the next `View`.
 */
export interface Observation {
  cue: CueKind;
  /** Who caused it, relative to the observer; null when nobody did (the bell rang). */
  who: "you" | "partner" | null;
  place: PlaceKey | null;
  end: EndId | null;
  post: number | null;
  /** Where a failed walk was heading (ropeShort, tooHeavy, tugged). */
  to: PlaceKey | null;
  amount: number;
}

/** Everything one player perceives now, plus the actions open to them. */
export interface View {
  chamber: 1 | 2 | 3;
  place: PlaceKey;
  /** Places seen fully, including the viewer's own. */
  visible: PlaceKey[];
  /** Places only glimpsed: people and rope ends shown, loose loads not. */
  glimpsed: PlaceKey[];
  hanging: EndId | null;
  holding: EndId[];
  partner: PartnerView | null;
  rope: RopeView;
  loads: LoadView[];
  posts: PostView[];
  plaque: boolean;
  actions: Choice[];
  rung: boolean;
}

/** Shared result once the bell has rung. */
export interface Completion {
  rung: boolean;
  moves: number;
  restarts: number;
}
