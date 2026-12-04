/**
 * Development preview: renders the game from the generated example views in
 * `server/examples/` without a server (`?preview=freight-planning`, `routing-juice-plan`,
 * `freight-failed`, `freight-act2`, `freight-done` and so on). Add `&intro` to a planning
 * fixture to open with the intro film; without it the preview skips the intro.
 *
 * `*-failed` fixtures are the tutorial's first plan failing (abandoned steps and a missed order).
 * Only for `vite dev`; production builds never load it. Actions are applied minimally:
 * `replay_finished` leaves the replay, `set_ready` toggles the flag, and the five note edits
 * (`add_job`, `remove_job`, `add_trip`, `set_trip_depart`, `truncate_trips`) change the
 * in-memory notes so that the grids can be clicked through and every edit clears the actor's
 * Ready, as the server does. The server's projections are not recomputed: Freight's cars,
 * order status, warnings and ready flags stay as the fixture had them, while Routing's stays
 * are re-derived from the trips (the Routing grid is drawn from them). Rejections are not
 * simulated.
 */
import { useState } from "react";
import { GameView } from "./GameView";
import type { Action, NoteEdit, Stay, View } from "./game";
import freightPlanning from "../../../server/examples/view-freight-planning.json";
import routingPlanning from "../../../server/examples/view-routing-planning.json";
import freightJuicePlan from "../../../server/examples/view-freight-juice-plan.json";
import routingJuicePlan from "../../../server/examples/view-routing-juice-plan.json";
import freightAfterRun from "../../../server/examples/view-freight-after-run.json";
import routingAfterRun from "../../../server/examples/view-routing-after-run.json";
import freightInterrupted from "../../../server/examples/view-freight-interrupted-replay.json";
import routingInterrupted from "../../../server/examples/view-routing-interrupted-replay.json";
import freightAct2 from "../../../server/examples/view-freight-act2.json";
import routingAct2 from "../../../server/examples/view-routing-act2.json";
import freightDone from "../../../server/examples/view-freight-scenario-done.json";

/**
 * A failed tutorial run built from the successful example: the first plan (couple a boxcar of oranges, then
 * load) cannot work because the yard boxcar is empty, so the engine leaves with nothing and O1 is missed.
 */
function failedRun(base: View): View {
  const run = structuredClone(base.last_run!);
  const op = (o: object) => o as never;
  const ev = (hour: number, kind: object) => ({ hour, kind } as never);
  const couple = { type: "couple", kind: "boxcar", load: { type: "loaded", commodity: "oranges" }, count: 1 };
  const load = { type: "load", commodity: "oranges", count: 1 };
  const deliver = { type: "deliver", order: "O1" };
  const common = { engine: "E1", stop: 0 };
  run.actual.events = [
    ev(0, { type: "op_abandoned", ...common, station: "corning", index: 0, op: op(couple), reason: { type: "no_matching_cars_in_yard", kind: "boxcar", load: { type: "loaded", commodity: "oranges" }, wanted: 1, found: 0, yard: [{ load: null, count: 1 }] } }),
    ev(0, { type: "op_abandoned", ...common, station: "corning", index: 1, op: op(load), reason: { type: "no_empty_cars_on_engine", kind: "boxcar", wanted: 1, found: 0 } }),
    ev(0, { type: "depart", engine: "E1", from: "corning", to: "dansville", stop: 0, arrive_hour: 2 }),
    ev(2, { type: "arrive", engine: "E1", station: "dansville", stop: 1 }),
    ev(2, { type: "op_abandoned", engine: "E1", stop: 1, station: "dansville", index: 0, op: op(deliver), reason: { type: "no_order_loads_on_engine", order: "O1", commodity: "oranges", coupled: [] } }),
    ev(5, { type: "order_missed", order: "O1", why: { type: "no_car_reached", commodity: "oranges", to: "dansville" } })
  ];
  run.actual.end_hour = 5; run.actual.success = false;
  run.success = false;
  run.orders = run.orders.map((o) => ({ ...o, delivered: 0, delivered_at: null, met: false }));
  run.actual.orders = run.orders;
  return { ...base, last_run: run };
}

const fixtures: Record<string, unknown> = {
  "freight-planning": freightPlanning, "routing-planning": routingPlanning,
  "freight-juice-plan": freightJuicePlan, "routing-juice-plan": routingJuicePlan,
  "freight-after-run": freightAfterRun, "routing-after-run": routingAfterRun,
  "freight-interrupted": freightInterrupted, "routing-interrupted": routingInterrupted,
  "freight-failed": failedRun(freightAfterRun as unknown as View), "routing-failed": failedRun(routingAfterRun as unknown as View),
  "freight-act2": freightAct2, "routing-act2": routingAct2, "freight-done": freightDone
};

/** The stays of one engine implied by its trips (what the server's Routing projection derives), given start position and times. */
function staysOf(view: View, engine: string, trips: { depart: number; to: string }[]): Stay[] {
  const b = view.briefing;
  const hours = (a: string, c: string) => (b.type === "routing" ? b.travel_times.find((t) => (t.a === a && t.b === c) || (t.a === c && t.b === a))?.hours ?? 0 : 0);
  const e = view.map.engines.find((x) => x.id === engine)!;
  const stays: Stay[] = [{ station: e.station, arrive: view.map.start_hour, depart: null }];
  for (const t of trips) {
    const last = stays[stays.length - 1];
    last.depart = t.depart;
    stays.push({ station: t.to, arrive: t.depart + hours(last.station, t.to), depart: null });
  }
  return stays;
}

/** Applies a note edit to the in-memory view (see the file comment for what is not recomputed). */
function applyEdit(view: View, e: NoteEdit): View {
  const next = structuredClone(view);
  const n = next.notes;
  if (n.type === "freight") {
    if (e.type === "add_job") n.jobs.push({ engine: e.engine, station: e.station, hour: e.hour, op: e.op });
    if (e.type === "remove_job") n.jobs.splice(e.index, 1);
  } else {
    const trips = n.engines[(e as { engine?: string }).engine ?? ""];
    if (e.type === "add_trip") trips.push({ depart: e.depart, to: e.to });
    if (e.type === "set_trip_depart") trips[e.index].depart = e.depart;
    if (e.type === "truncate_trips") trips.splice(e.from);
    for (const id of Object.keys(n.engines)) n.projection.engines[id] = staysOf(next, id, n.engines[id]);
  }
  next.ready = { ...next.ready, me: false };
  return next;
}

/** Hosts one example view inside the real GameView. */
export default function Preview() {
  const params = new URLSearchParams(window.location.search);
  const name = params.get("preview") ?? "freight-planning";
  try {
    if (params.has("intro")) localStorage.removeItem("night-freight.intro.preview");
    else localStorage.setItem("night-freight.intro.preview", "1");
  } catch { /* storage unavailable: the intro shows */ }
  const [view, setView] = useState(() => (fixtures[name] ?? freightPlanning) as unknown as View);
  const act = async (action: Action) => {
    console.info("preview action", action);
    if (action.type === "replay_finished") setView((o) => ({ ...o, phase: "planning", replay_finished: { me: false, partner: false } }));
    if (action.type === "set_ready") setView((o) => ({ ...o, ready: { ...o.ready, me: action.ready } }));
    if (action.type === "edit") setView((o) => applyEdit(o, action.edit));
    return { status: "accepted" as const };
  };
  const log = (text: string) => { console.info("preview log", text); return true; };
  return <GameView snapshot={{ view, interactionEnabled: true, act, log }} />;
}
