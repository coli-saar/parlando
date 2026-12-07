/**
 * Planning screen: the goal bar, the role's overview card, the plan grid and the
 * pinned Run bar.
 *
 * Owns the layout of the planning phase and nothing else: it renders four
 * siblings (`nf-goal`, `nf-top`, `nf-gridcard`, `nf-bar`) that the parent's CSS
 * grid places, so that the communication widget, which the parent keeps in one
 * place of the React tree, can sit beside the bar (speech mode) or in a right-hand
 * column (typed mode). The screen receives the view and an `act` function; every
 * edit goes to the server through `act` and the next view redraws everything, so
 * there is no local copy of the plan. Freight and Routing see different cards and
 * grids; neither is given the other's facts.
 */
import type { Action, View } from "../game";
import { EventsList } from "../replay/EventsList";
import { TutorialHint } from "../briefing/Tutorial";
import { FreightGrid, OrdersStrip, handlingText } from "./FreightGrid";
import { CarLegend } from "./shared";
import { GraphCard, RoutingGrid } from "./RoutingGrid";

/** Props of the planning screen. */
export interface PlanScreenProps {
  view: View;
  /** True while the plan may be edited. */
  enabled: boolean;
  /** True while this player has watched the film but the partner has not. */
  waitingPartnerFilm: boolean;
  act(action: Action): void;
}

/** The one-sentence goal of each role, ending with the instruction to run. */
function goalText(role: View["role"]): string {
  return role === "freight"
    ? "Plan the trains together with your partner so every order arrives on time. You decide what happens in the stations and when: couple cars, load, make juice, deliver. Routing decides where the engines are. Agree on the times, then press Run."
    : "Plan the trains together with your partner so every order arrives on time. You decide where each engine goes and when it leaves. Freight decides what happens in the stations. Agree on the times, then press Run.";
}

/** What each role knows and must ask the partner, as a compact collapsible line. */
function RoleBrief({ view: o }: { view: View }) {
  const freight = o.role === "freight";
  return (
    <details className="nf-brief" open={o.scenario_id === "tutorial" && o.runs_used === 0}>
      <summary>What you know, and what to ask your partner</summary>
      <p><b>You know:</b> {freight
        ? "the orders, the cars waiting in each yard, what each station stocks, and how long loading takes."
        : "which stations have a track between them, how long each trip takes, closed tracks, and how many cars each engine can pull."}</p>
      <p><b>Ask your partner:</b> {freight
        ? "when an engine can be at a station and how long trips take."
        : "what the orders are, what each station stocks, and when cargo work is done so the engine can leave."}</p>
    </details>
  );
}

/** Goal bar: scenario tags, the role chip, the goal sentence, the disruption news, the role brief and the last run. */
function GoalBar({ view: o, waitingPartnerFilm }: Pick<PlanScreenProps, "view" | "waitingPartnerFilm">) {
  const announcement = o.briefing.announcement;
  return (
    <section className="nf-card nf-goal" aria-label="Goal">
      <div className="nf-goal-row">
        <span className="nf-role-chip">You are {o.role === "freight" ? "Freight" : "Routing"}</span>
        <span className="nf-goal-text">{goalText(o.role)}</span>
      </div>
      <div className="nf-meta">
        <span className="nf-title">{o.scenario_title}</span>
        <span className="nf-tag">Scenario {o.scenario_index + 1}/{o.scenario_count}</span>
        <span className="nf-tag">Run {Math.min(o.runs_used + 1, o.max_runs)} of {o.max_runs}</span>
        {o.act === 2 && <span className="nf-tag nf-tag-alert">Replanning after the disruption</span>}
        <span className="nf-muted nf-summary">{o.scenario_summary}</span>
      </div>
      {announcement && <div className="nf-announce" role="alert"><strong>News from the line.</strong> {announcement.message}</div>}
      {waitingPartnerFilm && <div className="nf-announce nf-waiting" role="status">Waiting for your partner to finish watching the film…</div>}
      <TutorialHint view={o} />
      <div className="nf-extras">
        <RoleBrief view={o} />
        {o.last_run && (
          <details className="nf-lastrun">
            <summary>Last run (run {o.last_run.number}{o.last_run.success ? ", all orders met" : ""})</summary>
            <EventsList run={o.last_run} map={o.map} />
          </details>
        )}
      </div>
    </section>
  );
}

/** The pinned bar: the partner's readiness, the clearing rule and the Run button. */
function PinnedBar({ view: o, enabled, act }: Pick<PlanScreenProps, "view" | "enabled" | "act">) {
  const partner = o.role === "freight" ? "Routing" : "Freight";
  const { me, partner: theirs } = o.ready;
  return (
    <div className="nf-bar">
      <span className="nf-partner" role="status"><span className={`nf-dot${theirs ? " on" : ""}`} />{partner} is {theirs ? "ready" : "not ready yet"}</span>
      <span className="nf-spacer" />
      <span className="nf-muted nf-clears">Changing your plan clears your Ready.</span>
      <button type="button" className={`nf-primary nf-ready${me ? " on" : ""}`} data-tutorial="ready" disabled={!enabled}
        aria-pressed={me} onClick={() => act({ type: "set_ready", ready: !me })}>
        {me ? (theirs ? "Starting…" : `✓ Ready · waiting for ${partner} (click to cancel)`) : "▶ Run"}
      </button>
    </div>
  );
}

/** The four planning-phase blocks for the viewer's role. */
export function PlanScreen({ view: o, enabled, waitingPartnerFilm, act }: PlanScreenProps) {
  const { notes: n, briefing: b } = o;
  const f = n.type === "freight" && b.type === "freight" ? { notes: n, briefing: b } : null;
  const r = n.type === "routing" && b.type === "routing" ? { notes: n, briefing: b } : null;
  return (
    <>
      <GoalBar view={o} waitingPartnerFilm={waitingPartnerFilm} />
      {f && <OrdersStrip view={o} notes={f.notes} briefing={f.briefing} />}
      {r && <GraphCard view={o} briefing={r.briefing} />}
      <section className="nf-card nf-gridcard" aria-label="Plan" data-tutorial="grid">
        <div className="nf-gridhead">
          <h2>{f ? "What happens at each station" : "Where each engine is, hour by hour"}</h2>
          <div className="nf-legend">
            <span><span className="nf-sw" />{f ? "your jobs, listed at the hour they start" : "your trips, listed at the hour they leave"}</span>
            {f && <CarLegend />}
            <span>{f ? `Cars are shown as they stand at the end of each hour. ${handlingText(f.briefing)}.` : "Hover an engine's last stay to add a trip."}</span>
          </div>
        </div>
        <div className="nf-scroll">
          {f && <FreightGrid view={o} notes={f.notes} briefing={f.briefing} enabled={enabled} act={act} />}
          {r && <RoutingGrid view={o} notes={r.notes} briefing={r.briefing} enabled={enabled} act={act} />}
        </div>
      </section>
      <PinnedBar view={o} enabled={enabled} act={act} />
    </>
  );
}
