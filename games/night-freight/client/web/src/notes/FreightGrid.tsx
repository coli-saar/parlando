/**
 * Freight's planning screen: the orders strip and the time grid of jobs.
 *
 * Owns the presentation of Freight's own notes (`view.notes`, type `freight`) and
 * the translation of each gesture into one `add_job` or `remove_job` edit. The
 * grid has one column per station (its header says what the station stocks), one
 * derived "Attached to <engine>" column per engine, a "Start" row and one row per
 * hour. A cell shows the jobs that start there as chips, the cars standing in that
 * yard at the end of that hour (from the projection) and, where an engine's last
 * job at the station is done, a "ready to leave" flag. Jobs the projection says
 * cannot work are red with a plain reason. Nothing is kept locally except which
 * engine the player used last: every render comes from the view, so a rejected
 * edit needs no rollback. Freight never sees travel times or track facts, and
 * the grid never invents them: the "ready" flags are the only link to Routing.
 */
import { Fragment, useState } from "react";
import type { Action, Car, CarKind, Commodity, EngineId, FreightBriefing, Job, LoadFilter, Op, OrderState, RoleNotes, StationId, View } from "../game";
import { clock, commoditiesFor, describeCars, edit, plural, stationName } from "../game";
import { jobPhrase, reasonText } from "../replay/narrate";
import { CellAdd } from "./Menu";
import { CarRow, carSummary, hoursText, sameCars } from "./shared";

/** Props shared by the orders strip and the grid. */
export interface FreightProps {
  view: View;
  notes: Extract<RoleNotes, { type: "freight" }>;
  briefing: FreightBriefing;
  /** False while the plan may not be edited (not in planning, or interaction disabled). */
  enabled: boolean;
  act(action: Action): void;
}

/** Status words of an order in Freight's own projection: not delivered, delivered at a time, or too late. */
function orderStatus(o: OrderState): { text: string; tone: "" | "ok" | "bad" } {
  if (o.delivered < o.count) return { text: o.delivered > 0 ? `${o.delivered} of ${o.count} delivered in your plan` : "not delivered in your plan yet", tone: "" };
  const late = o.delivered_at !== null && o.delivered_at > o.deadline;
  const at = o.delivered_at !== null ? ` at ${clock(o.delivered_at)}` : "";
  return late ? { text: `delivered${at} · too late`, tone: "bad" } : { text: `✓ delivered${at}`, tone: "ok" };
}

/**
 * Where Freight can get each resource, in words, from its own briefing and the start of its projection: which station
 * stocks a commodity, which factory makes another from it, and how many boxcars and tankers stand in each yard.
 */
export function resourceLines(view: View, briefing: FreightBriefing, startCars: Car[]): { what: string; where: string }[] {
  const name = (id: StationId) => stationName(view.map, id);
  const lines: { what: string; where: string }[] = [];
  const stocked = new Map<string, StationId[]>();
  for (const s of briefing.stock) for (const c of s.commodities) stocked.set(c, [...(stocked.get(c) ?? []), s.station]);
  for (const [commodity, stations] of stocked) lines.push({ what: commodity, where: `at ${stations.map(name).join(", ")}` });
  for (const f of briefing.factories) lines.push({ what: f.output, where: `made at ${name(f.station)} from ${f.input} (${hoursText(f.hours)})` });
  for (const kind of ["boxcar", "tanker"] as CarKind[]) {
    const byYard = new Map<StationId, number>();
    for (const c of startCars) if (c.kind === kind && c.at.type === "yard") byYard.set(c.at.station, (byYard.get(c.at.station) ?? 0) + 1);
    if (byYard.size) lines.push({ what: `${kind}s`, where: [...byYard].map(([s, n]) => `${name(s)} ${n}`).join(" · ") });
  }
  return lines;
}

/** The strip above the grid: each order in words with its live status, and where to get what the orders need. */
export function OrdersStrip({ view, notes, briefing }: Pick<FreightProps, "view" | "notes" | "briefing">) {
  const final = notes.projection.hours[notes.projection.hours.length - 1]?.orders ?? notes.projection.start.orders;
  const resources = resourceLines(view, briefing, notes.projection.start.cars);
  return (
    <section className="nf-card nf-top nf-orders" aria-label="Orders and resources">
      <h3>{final.length === 1 ? "Order" : "Orders"}</h3>
      {final.map((o) => {
        const st = orderStatus(o);
        return (
          <span key={o.id} className="nf-order-item">
            <span><b>{o.id}</b> {plural(o.count, "car")} of {o.commodity} → <b>{stationName(view.map, o.to)}</b> by <b>{clock(o.deadline)}</b></span>
            <span className={`nf-status${st.tone ? ` ${st.tone}` : ""}`}>{st.text}</span>
          </span>
        );
      })}
      <div className="nf-resources" aria-label="Where to get things">
        <h3>Where to get things</h3>
        {resources.map((r) => <span key={r.what}><b>{r.what}</b> {r.where}</span>)}
      </div>
    </section>
  );
}

/** What a job chip says: "Couple 2 boxcars", "Load oranges ×2", "Make juice", "Deliver O1". */
export function jobLabel(op: Op, station: StationId, b: FreightBriefing): string {
  const times = (n: number) => (n > 1 ? ` ×${n}` : "");
  switch (op.type) {
    case "couple": return `Couple ${describeCars(op.kind, op.load, op.count)}`;
    case "uncouple": return `Uncouple ${describeCars(op.kind, op.load, op.count)}`;
    case "load": return `Load ${op.commodity}${times(op.count)}`;
    case "process": return `Make ${b.factories.find((f) => f.station === station)?.output ?? "goods"}${times(op.count)}`;
    case "deliver": return `Deliver ${op.order}`;
  }
}

/** The sentence under a red chip: why the projection says the job cannot work. */
function problemText(problem: Extract<RoleNotes, { type: "freight" }>["projection"]["warnings"][number]["problem"], job: Job, view: View): string {
  if (problem.type === "elsewhere") return `${job.engine} has no time to get to ${stationName(view.map, job.station)} by then.`;
  const text = reasonText(problem.reason, (id) => stationName(view.map, id), job.station).replace(/\.$/, "");
  return text[0].toUpperCase() + text.slice(1) + ".";
}

/** Choice of which cars a couple/uncouple job takes, as the menu's select values. */
type Which = "any" | "empty" | Commodity;

/** The `LoadFilter` a menu selection stands for. */
function filterOf(which: Which): LoadFilter {
  return which === "any" ? { type: "any" } : which === "empty" ? { type: "empty" } : { type: "loaded", commodity: which };
}

/** The menu body of one cell: only the jobs that make sense at this station, with a count and an engine choice. */
function AddJobMenu({ p, station, hour, engine, setEngine, close }: {
  p: FreightProps; station: StationId; hour: number; engine: EngineId; setEngine(e: EngineId): void; close(): void;
}) {
  const b = p.briefing;
  const [count, setCount] = useState(1);
  const [which, setWhich] = useState<Which>("any");
  const stationInfo = p.view.map.stations.find((s) => s.id === station);
  const kinds = [...new Set(b.cars.map((c) => c.kind))] as CarKind[];
  const stocked = (b.stock.find((s) => s.station === station)?.commodities ?? []).filter((c) => c !== "juice");
  const factory = b.factories.find((f) => f.station === station);
  const orders = b.orders.filter((o) => o.to === station);
  const add = (op: Op) => { p.act(edit({ type: "add_job", engine, station, hour, op })); close(); };
  const fits = (kind: CarKind) => which === "any" || which === "empty" || commoditiesFor(kind).includes(which);
  const hint = (ok: boolean) => (ok ? undefined : "That kind of car cannot carry this cargo");
  return (
    <>
      <div className="nf-menu-title">{stationInfo?.name ?? station} · {clock(hour)}</div>
      {p.view.map.engines.length > 1 && (
        <label className="nf-field">Engine
          <select value={engine} onChange={(e) => setEngine(e.target.value)}>
            {p.view.map.engines.map((e) => <option key={e.id} value={e.id}>{e.id}{e.failed ? " (failed)" : ""}</option>)}
          </select>
        </label>
      )}
      <div className="nf-field nf-count">How many cars
        <span className="nf-stepper">
          <button type="button" aria-label="Fewer" disabled={count <= 1} onClick={() => setCount(count - 1)}>−</button>
          <b>{count}</b>
          <button type="button" aria-label="More" disabled={count >= 9} onClick={() => setCount(count + 1)}>+</button>
        </span>
      </div>
      {kinds.map((k) => (
        <button key={`c${k}`} type="button" disabled={!fits(k)} title={hint(fits(k))}
          onClick={() => add({ type: "couple", kind: k, load: filterOf(which), count })}>
          Couple {describeCars(k, filterOf(which), count)} <span className="nf-sub">(attach to the engine)</span>
        </button>
      ))}
      {kinds.map((k) => (
        <button key={`u${k}`} type="button" disabled={!fits(k)} title={hint(fits(k))}
          onClick={() => add({ type: "uncouple", kind: k, load: filterOf(which), count })}>
          Uncouple {describeCars(k, filterOf(which), count)} <span className="nf-sub">(leave cars here)</span>
        </button>
      ))}
      {stocked.map((c) => (
        <button key={c} type="button" onClick={() => add({ type: "load", commodity: c, count })}>
          Load {c}{count > 1 ? ` into ${count} cars` : ""} <span className="nf-sub">(takes {hoursText(b.load_hours)})</span>
        </button>
      ))}
      {factory && (
        <button type="button" onClick={() => add({ type: "process", count })}>
          Make {factory.output}{count > 1 ? ` from ${count} cars` : ""} <span className="nf-sub">({factory.input} in, takes {hoursText(factory.hours)})</span>
        </button>
      )}
      {orders.map((o) => (
        <button key={o.id} type="button" onClick={() => add({ type: "deliver", order: o.id })}>
          Deliver {o.id} <span className="nf-sub">({plural(o.count, "car")} of {o.commodity})</span>
        </button>
      ))}
      {kinds.length > 0 && (
        <label className="nf-field">Which cars to couple or uncouple
          <select value={which} onChange={(e) => setWhich(e.target.value as Which)}>
            <option value="any">any</option>
            <option value="empty">only empty ones</option>
            {(["oranges", "bananas", "juice"] as Commodity[]).map((c) => <option key={c} value={c}>only loaded with {c}</option>)}
          </select>
        </label>
      )}
    </>
  );
}

/** One line of text about handling times, from the briefing: "Loading takes 1 hour · Making juice takes 1 hour". */
export function handlingText(b: FreightBriefing): string {
  const parts = [`Loading takes ${hoursText(b.load_hours)}`];
  for (const f of b.factories) parts.push(`Making ${f.output} takes ${hoursText(f.hours)}`);
  if (b.deliver_hours > 0) parts.push(`Delivering takes ${hoursText(b.deliver_hours)}`);
  return parts.join(" · ");
}

/** The time grid of Freight's jobs. */
export function FreightGrid(p: FreightProps) {
  const { view, notes, briefing: b, enabled } = p;
  const engines = view.map.engines.map((e) => e.id);
  const stations = view.map.stations;
  const proj = notes.projection;
  const [engine, setEngine] = useState<EngineId>(() => notes.jobs[notes.jobs.length - 1]?.engine ?? engines[0]);
  const warningOf = new Map(proj.warnings.map((w) => [w.job, w.problem]));
  const stocks = (id: StationId) => (b.stock.find((s) => s.station === id)?.commodities ?? []).join(", ");
  const yardCars = (cars: typeof proj.start.cars, id: StationId) => cars.filter((c) => c.at.type === "yard" && c.at.station === id);
  const attached = (cars: typeof proj.start.cars, id: EngineId) => cars.filter((c) => c.at.type === "coupled" && c.at.engine === id);
  const columns = `52px repeat(${engines.length}, minmax(72px, 0.5fr)) repeat(${stations.length}, minmax(112px, 1fr))`;

  return (
    <div className="nf-tg" style={{ gridTemplateColumns: columns }}>
      <div className="nf-colh nf-corner" />
      {engines.map((e) => <div key={e} className="nf-colh nf-derived">Attached<small>to {e}</small></div>)}
      {stations.map((s) => (
        <div key={s.id} className="nf-colh">
          {s.name}
          {stocks(s.id) && <small>has {stocks(s.id)}</small>}
          {s.factory && b.factories.some((f) => f.station === s.id) && <small>factory: {b.factories.find((f) => f.station === s.id)!.input} → {b.factories.find((f) => f.station === s.id)!.output}</small>}
        </div>
      ))}

      <div className="nf-hour nf-start">Start</div>
      {engines.map((e) => <div key={e} className="nf-cell nf-derived"><CarRow cars={attached(proj.start.cars, e)} /><small className="nf-carsum">{carSummary(attached(proj.start.cars, e))}</small></div>)}
      {stations.map((s) => <div key={s.id} className="nf-cell nf-derived"><CarRow cars={yardCars(proj.start.cars, s.id)} /><small className="nf-carsum">{carSummary(yardCars(proj.start.cars, s.id))}</small></div>)}

      {proj.hours.map((state, row) => {
        const h = state.hour;
        const before = row === 0 ? proj.start : proj.hours[row - 1];
        return (
          <Fragment key={h}>
          <div className="nf-hour">{clock(h)}</div>
          {engines.map((e) => (
            <div key={`a${h}${e}`} className="nf-cell nf-derived">
              {attached(state.cars, e).length ? <CarRow cars={attached(state.cars, e)} /> : <span className="nf-dash">–</span>}
            </div>
          ))}
          {stations.map((s) => {
            const here = notes.jobs.map((job, i) => ({ job, i })).filter(({ job }) => job.station === s.id && job.hour === h);
            const ready = proj.ready.filter((r) => r.station === s.id && Math.min(r.hour, view.map.horizon) === h);
            return (
              <div key={`c${h}${s.id}`} className="nf-cell">
                {here.map(({ job, i }) => {
                  const problem = warningOf.get(i);
                  return (
                    <div key={i}>
                      <div className={`nf-chip${problem ? " warn" : ""}`}>
                        <span>{jobLabel(job.op, s.id, b)}</span>
                        {engines.length > 1 && <small>{job.engine}</small>}
                        <button type="button" className="nf-x" disabled={!enabled} aria-label={`Remove: ${jobLabel(job.op, s.id, b)} at ${s.name}, ${clock(h)}`}
                          title="Remove this job" onClick={() => p.act(edit({ type: "remove_job", index: i }))}>×</button>
                      </div>
                      {problem && <div className="nf-wmsg">⚠ {problemText(problem, job, view)}</div>}
                    </div>
                  );
                })}
                {ready.map((r) => <div key={r.engine} className="nf-chip flag">⚑ {r.engine} ready to leave {clock(r.hour)}</div>)}
                {/* Cars are drawn where a yard's contents change; while they stand still a thin line carries them on. */}
                {sameCars(yardCars(state.cars, s.id), yardCars(before.cars, s.id))
                  ? yardCars(state.cars, s.id).length > 0 && <div className="nf-still" aria-hidden="true" title="The cars stay here" />
                  : <CarRow cars={yardCars(state.cars, s.id)} />}
                <CellAdd label="＋ job" inline={here.length > 0 || ready.length > 0} ariaLabel={`Add a job at ${s.name}, ${clock(h)}`} disabled={!enabled || notes.jobs.length >= 24}>
                  {(close) => <AddJobMenu p={p} station={s.id} hour={h} engine={engine} setEngine={setEngine} close={close} />}
                </CellAdd>
              </div>
            );
          })}
          </Fragment>
        );
      })}
    </div>
  );
}
