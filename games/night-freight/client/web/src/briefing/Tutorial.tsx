/**
 * Tutorial guidance for the `tutorial` scenario: a short hint in the goal bar
 * that points at the plan grid and the Run button, and a one-line hint over the
 * film.
 *
 * Owns the wording per role and stage. The stage derives from the view alone
 * (runs used, readiness, whether the player's plan contains anything yet), so it
 * survives reloads. `TutorialHint` also toggles the `nf-pulse` class on the
 * element it points at (`data-tutorial="grid"` or `"ready"`) and removes it when
 * the stage changes or the hint unmounts.
 */
import { useEffect } from "react";
import type { View } from "../game";

/** Stage of the tutorial on a planning screen. */
function stage(o: View): "write" | "ready" | "retry" {
  if (o.runs_used > 0) return "retry";
  const touched = o.notes.type === "freight" ? o.notes.jobs.length > 0 : Object.values(o.notes.engines).some((trips) => trips.length > 0);
  return touched && !o.ready.me ? "ready" : "write";
}

/** The words of one stage for one role. */
function wording(o: View, s: ReturnType<typeof stage>): string {
  if (s === "ready") return "When you both think the plan is right, press Run. Changing your plan takes your Ready back.";
  if (s === "retry") return "A run only tests your joint plan. Read the Events list under “Last run”: it says what went wrong and when. Talk it over, fix your own plan and run again.";
  return o.role === "freight"
    ? "You know the order and that a boxcar waits in the yard. Hover a cell and press “＋ job”: attach the boxcar to the engine, load it with oranges, and deliver the order where it must go. Ask Routing when the engine gets there."
    : "You know how long each trip takes. Hover a row of the engine's column and press “＋ trip” to send it to a neighbouring station. Ask Freight how long its work takes before the engine may leave.";
}

/** Planning hint for the tutorial, or nothing outside the tutorial's planning phase. */
export function TutorialHint({ view: o }: { view: View }) {
  const active = o.scenario_id === "tutorial" && o.phase === "planning";
  const s = stage(o);
  useEffect(() => {
    if (!active) return;
    const target = document.querySelector(s === "ready" ? '[data-tutorial="ready"]' : '[data-tutorial="grid"]');
    target?.classList.add("nf-pulse");
    return () => target?.classList.remove("nf-pulse");
  }, [active, s]);
  if (!active) return null;
  return <aside className="nf-tutorial" role="note"><strong>Tutorial</strong> {wording(o, s)}</aside>;
}

/** One-line hint shown on top of the tutorial film. */
export function TutorialFilmHint() {
  return <aside className="nf-tutorial nf-tutorial-film" role="note"><strong>Tutorial</strong> The film shows what really happened. If something went wrong, the Events list afterwards says why.</aside>;
}
