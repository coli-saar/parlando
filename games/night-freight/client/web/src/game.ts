/**
 * Wire types for Night Freight, mirroring `server/WIRE-FORMAT.md` exactly.
 *
 * Everything here describes JSON that the Rust component produces (views, traces)
 * or accepts (actions). Keys are snake_case, enums with data are internally tagged
 * with `type`, optional values are `null` and never omitted. The helpers at the
 * bottom construct actions and format a few shared values; they hold no state.
 */

/** The two roles; which Parlando seat plays which is server configuration. */
export type Role = "freight" | "routing";
export type EngineId = string;
export type StationId = string;
export type OrderId = string;
export type CarKind = "boxcar" | "tanker";
export type Commodity = "oranges" | "bananas" | "juice";

/** Which cars a couple/uncouple step takes: any car, only empty cars, or only cars loaded with a commodity. */
export type LoadFilter = { type: "any" } | { type: "empty" } | { type: "loaded"; commodity: Commodity };

/** What one Freight job does (see "Op" in the wire document). */
export type Op =
  | { type: "couple"; kind: CarKind; load: LoadFilter; count: number }
  | { type: "uncouple"; kind: CarKind; load: LoadFilter; count: number }
  | { type: "load"; commodity: Commodity; count: number }
  | { type: "process"; count: number }
  | { type: "deliver"; order: OrderId };

/** One Freight job: an op to run with `engine` at `station` from `hour` on. */
export interface Job { engine: EngineId; station: StationId; hour: number; op: Op }

/** One Routing trip: leave the engine's current station at `depart` for the adjacent station `to`. */
export interface Trip { depart: number; to: StationId }

/** Edits the server accepts on the actor's own notes: Routing edits trips, Freight edits jobs. */
export type NoteEdit =
  | { type: "add_trip"; engine: EngineId; depart: number; to: StationId }
  | { type: "set_trip_depart"; engine: EngineId; index: number; depart: number }
  | { type: "truncate_trips"; engine: EngineId; from: number }
  | { type: "add_job"; engine: EngineId; station: StationId; hour: number; op: Op }
  | { type: "remove_job"; index: number };

/** Every action the client may send. */
export type Action =
  | { type: "edit"; edit: NoteEdit }
  | { type: "set_ready"; ready: boolean }
  | { type: "replay_finished" }
  | { type: "continue" };

export interface Car {
  id: number;
  kind: CarKind;
  load: Commodity | null;
  at: { type: "yard"; station: StationId } | { type: "coupled"; engine: EngineId };
}

export interface OrderState {
  id: OrderId;
  commodity: Commodity;
  count: number;
  to: StationId;
  deadline: number;
  delivered: number;
  delivered_at: number | null;
}

export interface OrderOutcome extends OrderState { met: boolean }

export interface MapStation { id: StationId; name: string; factory: boolean }
export interface MapEdge { a: StationId; b: StationId }
export interface MapEngine { id: EngineId; station: StationId; failed: boolean; available_from: number | null }
export interface GameMap {
  stations: MapStation[];
  edges: MapEdge[];
  engines: MapEngine[];
  horizon: number;
  start_hour: number;
}

export interface Announcement {
  type: "engine_failure" | "track_closure" | "late_order";
  message: string;
  [key: string]: unknown;
}

export interface FreightBriefing {
  type: "freight";
  orders: OrderState[];
  cars: Car[];
  stock: { station: StationId; commodities: Commodity[] }[];
  factories: { station: StationId; input: Commodity; output: Commodity; hours: number }[];
  load_hours: number;
  deliver_hours: number;
  announcement: Announcement | null;
}

export interface RoutingBriefing {
  type: "routing";
  travel_times: { a: StationId; b: StationId; hours: number }[];
  restrictions: { a: StationId; b: StationId; from_hour: number; until_hour: number }[];
  capacities: { engine: EngineId; capacity: number }[];
  announcement: Announcement | null;
}

export type Briefing = FreightBriefing | RoutingBriefing;

export interface WorldSnapshot {
  hour: number;
  engines: { id: EngineId; station: StationId; capacity: number; available_from: number; arrived_at: number; failed: boolean }[];
  cars: Car[];
  orders: OrderState[];
}

export type DisruptionNotice =
  | { type: "engine_failure"; engine: EngineId; station: StationId }
  | { type: "track_closure"; a: StationId; b: StationId }
  | { type: "late_order" };

/** A count of cars with one load (`null` = empty), as listed in failure reasons. */
export interface CarCount { load: Commodity | null; count: number }

/** Why a step never ran (`op_abandoned.reason`). */
export type FailReason =
  | { type: "no_matching_cars_in_yard"; kind: CarKind; load: LoadFilter; wanted: number; found: number; yard: CarCount[] }
  | { type: "over_capacity"; wanted: number; carried: number; capacity: number }
  | { type: "no_matching_cars_on_engine"; kind: CarKind; load: LoadFilter; wanted: number; found: number; coupled: CarCount[] }
  | { type: "no_stock_here"; commodity: Commodity }
  | { type: "no_empty_cars_on_engine"; kind: CarKind; wanted: number; found: number }
  | { type: "no_factory_here" }
  | { type: "no_input_cars"; load: Commodity | null; wanted: number; found: number }
  | { type: "wrong_destination"; order: OrderId; to: StationId }
  | { type: "no_order_loads_on_engine"; order: OrderId; commodity: Commodity; coupled: CarCount[] }
  | { type: "order_filled"; order: OrderId }
  | { type: "unknown_order"; order: OrderId };

/** Why an order was missed (`order_missed.why`). */
export type MissReason =
  | { type: "no_car_reached"; commodity: Commodity; to: StationId }
  | { type: "reached_after_deadline"; commodity: Commodity; to: StationId; reached_at: number; deadline: number }
  | { type: "reached_not_delivered"; commodity: Commodity; to: StationId; reached_at: number; delivered: number; count: number }
  | { type: "delivered_after_deadline"; commodity: Commodity; to: StationId; delivered_at: number; deadline: number };

export type EventKind =
  | { type: "arrive"; engine: EngineId; station: StationId; stop: number }
  | { type: "depart"; engine: EngineId; from: StationId; to: StationId; stop: number; arrive_hour: number }
  | { type: "hold"; engine: EngineId; station: StationId; reason: "signal" | "closed" }
  | { type: "op_started"; engine: EngineId; station: StationId; stop: number; index: number; op: Op; finish_hour: number }
  | { type: "op_done"; engine: EngineId; station: StationId; stop: number; index: number; op: Op; cars: number[] }
  | { type: "op_abandoned"; engine: EngineId; station: StationId; stop: number; index: number; op: Op; reason: FailReason }
  | { type: "op_unreached"; engine: EngineId; station: StationId; hour: number; index: number; op: Op }
  | { type: "order_met"; order: OrderId }
  | { type: "order_missed"; order: OrderId; why: MissReason }
  | { type: "disrupted"; what: DisruptionNotice };

export interface GameEvent { hour: number; kind: EventKind }

export interface Trace {
  initial: WorldSnapshot;
  events: GameEvent[];
  end_hour: number;
  orders: OrderOutcome[];
  success: boolean;
}

export interface LastRun {
  number: number;
  act: number;
  success: boolean;
  interrupted_at: number | null;
  actual: Trace;
  orders: OrderOutcome[];
}

export interface Score {
  scenario: string;
  orders_met: number;
  orders_total: number;
  runs_used: number;
  replanned: boolean;
}

/** The state a Freight projection predicts for the end of one hour: where every car stands and how far each order is delivered. */
export interface ProjectedState { hour: number; cars: Car[]; orders: OrderState[] }

/** Why a Freight job cannot work in the projection: a failed precondition, or an engine with no time to be there. */
export type JobProblem = { type: "impossible"; reason: FailReason } | { type: "elsewhere" };

/** Freight's projection of its own jobs (assuming every engine is where its jobs need it). */
export interface FreightProjection {
  start: ProjectedState;
  /** The end of each hour from `map.start_hour` to 24, index 0 being the start hour. */
  hours: ProjectedState[];
  warnings: { job: number; problem: JobProblem }[];
  /** The hour an engine's last job at a station is done: the earliest hour it may leave. */
  ready: { engine: EngineId; station: StationId; hour: number }[];
}

/** One stay of an engine in Routing's projection: `depart` is `null` for the last stay. */
export interface Stay { station: StationId; arrive: number; depart: number | null }

/** Why a Routing trip is suspicious: it enters a closed track, or shares a track with another trip. */
export type TripProblem = { type: "closed"; until: number } | { type: "shares_track"; engine: EngineId; until: number };

/** Routing's projection of its own trips. */
export interface RoutingProjection {
  engines: Record<EngineId, Stay[]>;
  warnings: { engine: EngineId; trip: number; problem: TripProblem }[];
}

/** The viewer's own notes with the projection of them; the partner's notes never reach the client. */
export type RoleNotes =
  | { type: "freight"; jobs: Job[]; projection: FreightProjection }
  | { type: "routing"; engines: Record<EngineId, Trip[]>; projection: RoutingProjection };

export type Phase = "planning" | "replaying" | "scenario_done" | "finished";
export interface Flag { me: boolean; partner: boolean }

/** The role view delivered as `snapshot.view`. */
export interface View {
  role: Role;
  phase: Phase;
  act: number;
  scenario_index: number;
  scenario_count: number;
  scenario_id: string;
  scenario_title: string;
  scenario_summary: string;
  runs_used: number;
  max_runs: number;
  map: GameMap;
  briefing: Briefing;
  notes: RoleNotes;
  ready: Flag;
  replay_finished: Flag;
  continue: Flag;
  last_run: LastRun | null;
  scores: Score[];
}

export interface Completion { scores: Score[] }

/** Builds the `edit` action wrapping a note edit. */
export function edit(edit: NoteEdit): Action { return { type: "edit", edit }; }

/** Human-readable station name from the shared map, falling back to the id. */
export function stationName(map: GameMap, id: StationId): string {
  return map.stations.find((s) => s.id === id)?.name ?? id;
}

/**
 * Formats a game hour as a 24-hour clock time such as "07:00" or "15:50". Every time the
 * client shows (deadlines, departures, captions, the film clock) goes through this function.
 * The end of the day, hour 24, reads "24:00"; later times of an overrunning day wrap to the
 * next morning. Minutes are floored so the film clock never runs ahead of the action.
 */
export function clock(hour: number): string {
  const total = Math.floor(hour * 60 + 1e-6);
  if (total === 24 * 60) return "24:00";
  const t = ((total % (24 * 60)) + 24 * 60) % (24 * 60);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${pad(Math.floor(t / 60))}:${pad(t % 60)}`;
}

/** Commodities a car kind can carry: boxcars take oranges and bananas, tankers take juice. */
export function commoditiesFor(kind: CarKind): Commodity[] {
  return kind === "boxcar" ? ["oranges", "bananas"] : ["juice"];
}

/** Plural-aware noun: `plural(2, "boxcar")` is "2 boxcars". */
export function plural(n: number, noun: string): string { return `${n} ${noun}${n === 1 ? "" : "s"}`; }

/** English for a car group, e.g. "1 boxcar", "2 empty tankers", "1 boxcar of oranges". */
export function describeCars(kind: CarKind, load: LoadFilter | Commodity | null, count: number): string {
  const f: LoadFilter = load === null ? { type: "empty" } : typeof load === "string" ? { type: "loaded", commodity: load } : load;
  const noun = plural(count, kind);
  if (f.type === "empty") return noun.replace(" ", " empty ");
  return f.type === "loaded" ? `${noun} of ${f.commodity}` : noun;
}
