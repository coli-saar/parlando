/**
 * Routing's planning screen: the railway graph with trip times and the time grid
 * of trips, one column per engine.
 *
 * Owns the presentation of Routing's own notes (`view.notes`, type `routing`) and
 * the translation of each gesture into one `add_trip`, `set_trip_depart` or
 * `truncate_trips` edit. Each engine column shows, hour by hour, where the engine
 * is (a coloured lane per station stay, hatched "on the way" rows between), a
 * "Leave for X" chip on the hour a trip starts and, on the engine's last stay, a
 * hover "＋ trip" that offers the stations next to where the engine then is.
 * The graph shows stations and trip times only, never cargo, orders or an engine:
 * those are Freight's facts and must not leak through the planning screen. Every
 * render comes from the view; nothing is kept locally.
 */
import { Fragment } from "react";
import type { Action, EngineId, RoleNotes, RoutingBriefing, Stay, StationId, TripProblem, View } from "../game";
import { clock, edit, plural, stationName } from "../game";
import { stationSite } from "../scene/geography";
import { CellAdd } from "./Menu";
import { closedText, stationTone } from "./shared";

/** Props shared by the graph and the grid. */
export interface RoutingProps {
  view: View;
  notes: Extract<RoleNotes, { type: "routing" }>;
  briefing: RoutingBriefing;
  /** False while the plan may not be edited (not in planning, or interaction disabled). */
  enabled: boolean;
  act(action: Action): void;
}

/** The trip time between two neighbouring stations, from Routing's briefing. */
function tripHours(b: RoutingBriefing, a: StationId, c: StationId): number {
  return b.travel_times.find((t) => (t.a === a && t.b === c) || (t.a === c && t.b === a))?.hours ?? 0;
}

/** The stations with a direct track to `station`. */
function neighbours(view: View, station: StationId): StationId[] {
  return view.map.edges.flatMap((e) => (e.a === station ? [e.b] : e.b === station ? [e.a] : []));
}

/** Plain sentence for a trip warning. */
function problemText(p: TripProblem, horizon: number): string {
  return p.type === "closed" ? `This track is closed ${closedText(p.until, horizon)}.` : `${p.engine} uses this track ${closedText(p.until, horizon)}: one train at a time.`;
}

/** The static railway graph: stations as dots, trip times on the tracks, closures in red. */
export function RoutingGraph({ view, briefing: b }: Pick<RoutingProps, "view" | "briefing">) {
  const W = 440, H = 190, pad = { x: 56, top: 24, bottom: 10 };
  const sites = view.map.stations.map((s, i) => ({ id: s.id, name: s.name, ...stationSite(s.id, i) }));
  const xs = sites.map((s) => s.x), zs = sites.map((s) => s.z);
  const x0 = Math.min(...xs), x1 = Math.max(...xs), z0 = Math.min(...zs), z1 = Math.max(...zs);
  const px = (x: number) => pad.x + ((x - x0) / Math.max(1, x1 - x0)) * (W - 2 * pad.x);
  const py = (z: number) => pad.top + ((z1 - z) / Math.max(1, z1 - z0)) * (H - pad.top - pad.bottom);
  const at = (id: StationId) => { const s = sites.find((q) => q.id === id)!; return { x: px(s.x), y: py(s.z) }; };
  return (
    <svg className="nf-map" viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Railway map with trip times">
      {view.map.edges.map((e) => {
        const A = at(e.a), B = at(e.b);
        const closed = b.restrictions.filter((r) => (r.a === e.a && r.b === e.b) || (r.a === e.b && r.b === e.a));
        return (
          <g key={`${e.a}-${e.b}`}>
            <line className={`nf-edge${closed.length ? " closed" : ""}`} x1={A.x} y1={A.y} x2={B.x} y2={B.y} />
            <text className="nf-edge-l" x={(A.x + B.x) / 2 + (Math.abs(A.x - B.x) < 4 ? 8 : 0)} y={(A.y + B.y) / 2 + 4} textAnchor={Math.abs(A.x - B.x) < 4 ? "start" : "middle"}>
              {tripHours(b, e.a, e.b)} h
            </text>
            {closed.map((r, i) => (
              <text key={i} className="nf-edge-closed" x={(A.x + B.x) / 2} y={(A.y + B.y) / 2 + 17 + 12 * i} textAnchor="middle">
                closed {clock(r.from_hour)}–{r.until_hour > view.map.horizon ? "end of day" : clock(r.until_hour)}
              </text>
            ))}
          </g>
        );
      })}
      {sites.map((s) => {
        const p = at(s.id);
        return (
          <g key={s.id}>
            <circle className="nf-node" cx={p.x} cy={p.y} r={9} />
            <text className="nf-node-l" x={p.x} y={p.y - 15} textAnchor="middle">{s.name}</text>
          </g>
        );
      })}
    </svg>
  );
}

/** The card above Routing's grid: the graph and what it shows. */
export function GraphCard(p: Pick<RoutingProps, "view" | "briefing">) {
  return (
    <section className="nf-card nf-top nf-graphcard" aria-label="Trip times">
      <RoutingGraph {...p} />
      <div className="nf-cap">
        <b>Trip times</b>
        <span className="nf-muted">Hours between neighbouring stations. Only one train at a time on each track.</span>
      </div>
    </section>
  );
}

/** What fills one hour row of an engine's column. */
type Lane =
  | { kind: "transit"; to: StationId; arrives: number; first: boolean }
  | { kind: "stay"; stay: Stay; index: number; first: boolean };

/** The lane of `engine` at hour `h`, derived from its stays; the first stay's rows start at `start`. */
function laneAt(stays: Stay[], h: number, start: number): Lane | null {
  for (let i = 0; i < stays.length; i++) {
    const s = stays[i];
    if (h >= s.arrive && (s.depart === null || h <= s.depart)) return { kind: "stay", stay: s, index: i, first: h === Math.max(s.arrive, start) };
    const next = stays[i + 1];
    if (s.depart !== null && next && h > s.depart && h < next.arrive) return { kind: "transit", to: next.station, arrives: next.arrive, first: h === s.depart + 1 };
  }
  return null;
}

/** The time grid of trips: one column per engine. */
export function RoutingGrid(p: RoutingProps) {
  const { view, notes, briefing: b, enabled } = p;
  const engines = view.map.engines;
  const start = view.map.start_hour;
  const hours = Array.from({ length: view.map.horizon - start + 1 }, (_, i) => start + i);
  const cap = (e: EngineId) => b.capacities.find((c) => c.engine === e)?.capacity;
  const warnings = (e: EngineId, trip: number) => notes.projection.warnings.filter((w) => w.engine === e && w.trip === trip);

  return (
    <div className="nf-tg" style={{ gridTemplateColumns: `58px repeat(${engines.length}, minmax(168px, 1fr))` }}>
      <div className="nf-colh nf-corner" />
      {engines.map((e) => (
        <div key={e.id} className="nf-colh">
          Engine {e.id}
          <small>{cap(e.id) !== undefined ? `pulls up to ${plural(cap(e.id)!, "car")}` : ""}{e.failed ? " · failed, cannot leave" : e.available_from ? ` · available from ${clock(e.available_from)}` : ""}</small>
        </div>
      ))}
      {hours.map((h) => (
        <Fragment key={h}>
          <div className="nf-hour">{clock(h)}</div>
          {engines.map((e) => {
            const stays = notes.projection.engines[e.id] ?? [];
            const trips = notes.engines[e.id] ?? [];
            const lane = laneAt(stays, h, start);
            if (!lane) return <div key={e.id} className="nf-cell" />;
            if (lane.kind === "transit") {
              return <div key={e.id} className="nf-cell nf-transit">{lane.first ? `on the way to ${stationName(view.map, lane.to)} · arrives ${clock(lane.arrives)}` : "on the way"}</div>;
            }
            const { stay, index } = lane;
            const tone = stationTone(view.map, stay.station);
            const leaving = stay.depart === h && index < trips.length;
            const trip = trips[index];
            const hoursOnWay = leaving ? tripHours(b, stay.station, trip.to) : 0;
            const nextStay = stays[index + 1];
            const canEarlier = leaving && h - 1 >= stay.arrive;
            const canLater = leaving && h + 1 <= view.map.horizon && (!nextStay || nextStay.depart === null || h + 1 + hoursOnWay <= nextStay.depart);
            const canAdd = stay.depart === null && h >= stay.arrive && trips.length < 12 && !e.failed;
            return (
              <div key={e.id} className="nf-cell nf-lane" style={{ ["--c" as string]: tone.stripe, ["--bg2" as string]: tone.wash }}>
                {lane.first && <div className="nf-where">{stationName(view.map, stay.station)}{index > 0 && <small> · arrives</small>}</div>}
                {leaving && (
                  <>
                    <div className={`nf-chip${warnings(e.id, index).length ? " warn" : ""}`}>
                      <span>➜ Leave for {stationName(view.map, trip.to)}</span>
                      <small>{hoursOnWay} h · arrives {clock(h + hoursOnWay)}</small>
                      <span className="nf-nudge">
                        <button type="button" disabled={!enabled || !canEarlier} aria-label="Leave one hour earlier" title="Leave one hour earlier"
                          onClick={() => p.act(edit({ type: "set_trip_depart", engine: e.id, index, depart: h - 1 }))}>◂</button>
                        <button type="button" disabled={!enabled || !canLater} aria-label="Leave one hour later" title="Leave one hour later"
                          onClick={() => p.act(edit({ type: "set_trip_depart", engine: e.id, index, depart: h + 1 }))}>▸</button>
                      </span>
                      <button type="button" className="nf-x" disabled={!enabled} aria-label={`Remove the trip to ${stationName(view.map, trip.to)} and all later trips of ${e.id}`}
                        title="Remove this trip and all later ones" onClick={() => p.act(edit({ type: "truncate_trips", engine: e.id, from: index }))}>×</button>
                    </div>
                    {warnings(e.id, index).map((w, i) => <div key={i} className="nf-wmsg">⚠ {problemText(w.problem, view.map.horizon)}</div>)}
                  </>
                )}
                {canAdd && !leaving && (
                  <CellAdd label="＋ trip" inline ariaLabel={`Send ${e.id} on from ${stationName(view.map, stay.station)} at ${clock(h)}`} disabled={!enabled}>
                    {(close) => (
                      <>
                        <div className="nf-menu-title">Leave {stationName(view.map, stay.station)} at {clock(h)} for</div>
                        {neighbours(view, stay.station).map((to) => (
                          <button key={to} type="button" onClick={() => { p.act(edit({ type: "add_trip", engine: e.id, depart: h, to })); close(); }}>
                            {stationName(view.map, to)} <span className="nf-sub">· {tripHours(b, stay.station, to)} h</span>
                          </button>
                        ))}
                      </>
                    )}
                  </CellAdd>
                )}
              </div>
            );
          })}
        </Fragment>
      ))}
    </div>
  );
}
