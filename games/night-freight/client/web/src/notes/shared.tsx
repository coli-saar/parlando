/**
 * Shared pieces of the two planning grids: station colours, car icons and the
 * plain-English sentences that both grids and the goal bar use.
 *
 * Owns presentation helpers only; none of them reads game state beyond its
 * arguments. The grids rely on `stationTone` giving every station of one map the
 * same colours in every render, on `CarRow` rendering nothing for an empty list,
 * and on `hoursText` / `closedText` being the only places that word durations
 * and closures.
 */
import type { Car, GameMap, StationId } from "../game";
import { clock, describeCars, plural } from "../game";

/** Colours of one station: the lane stripe and a pale background. */
export interface Tone { stripe: string; wash: string }

const TONES: Tone[] = [
  { stripe: "#6f9bd0", wash: "#e8f0fa" }, { stripe: "#d4b36a", wash: "#faf1dc" }, { stripe: "#6fb596", wash: "#e8f4ee" },
  { stripe: "#b9a3cf", wash: "#f2ecf8" }, { stripe: "#d08a8a", wash: "#f8e9e9" }, { stripe: "#8fb3b8", wash: "#e8f2f3" }
];

/** The colours of a station, fixed by its position in the shared map. */
export function stationTone(map: GameMap, id: StationId): Tone {
  const i = map.stations.findIndex((s) => s.id === id);
  return TONES[(i < 0 ? 0 : i) % TONES.length];
}

/** Title text of a car icon: "boxcar of oranges" or "empty tanker". */
function carTitle(car: Car): string {
  return car.load ? `${car.kind} of ${car.load}` : `empty ${car.kind}`;
}

/** One small icon of a boxcar (rectangle) or tanker (rounded) whose inner block is coloured by its cargo. */
export function CarIcon({ car }: { car: Car }) {
  return (
    <span className={`nf-car nf-car-${car.kind}`} title={carTitle(car)} role="img" aria-label={carTitle(car)}>
      <i className={`nf-cargo nf-cargo-${car.load ?? "none"}`} />
    </span>
  );
}

/** Words for a group of cars, counted by kind and load: "1 empty boxcar", "2 boxcars of oranges". */
export function carSummary(cars: Car[]): string {
  const groups = new Map<string, { car: Car; n: number }>();
  for (const c of cars) {
    const key = `${c.kind}:${c.load ?? ""}`;
    groups.set(key, { car: c, n: (groups.get(key)?.n ?? 0) + 1 });
  }
  return [...groups.values()].map(({ car, n }) => describeCars(car.kind, car.load, n)).join(", ");
}

/** Explains the car icons once, with real icons: a boxcar and a tanker, empty and loaded. */
export function CarLegend() {
  const car = (kind: Car["kind"], load: Car["load"]): Car => ({ id: 0, kind, load, at: { type: "yard", station: "" } });
  return (
    <span className="nf-carlegend">
      <span><CarIcon car={car("boxcar", null)} /> empty boxcar</span>
      <span><CarIcon car={car("boxcar", "oranges")} /> loaded boxcar</span>
      <span><CarIcon car={car("tanker", "juice")} /> tanker</span>
    </span>
  );
}

/** A wrapping row of car icons; renders nothing for an empty list. */
export function CarRow({ cars }: { cars: Car[] }) {
  if (!cars.length) return null;
  return <div className="nf-cars">{cars.map((c) => <CarIcon key={c.id} car={c} />)}</div>;
}

/** "1 hour", "3 hours". */
export function hoursText(n: number): string { return plural(n, "hour"); }

/** "until 09:00", or "until the end of the day" for a closure that outlasts the day (`until` after `horizon`). */
export function closedText(until: number, horizon: number): string { return until > horizon ? "until the end of the day" : `until ${clock(until)}`; }

/** Whether two lists of cars (in car-id order) hold the same cars with the same loads. */
export function sameCars(a: Car[], b: Car[]): boolean {
  return a.length === b.length && a.every((c, i) => c.id === b[i].id && c.load === b[i].load);
}
