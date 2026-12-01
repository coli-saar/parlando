/**
 * Developer-only fixture browser: renders recorded views and observations from `previewViews.json`
 * (regenerate it with `npm run fixtures`) for either role without contacting a participant server,
 * and echoes the action a click would send.
 *
 * Stepping forward one fixture at a time (the arrow keys or the step buttons) keeps the scene
 * mounted, so state changes and cues animate as they would live. Jumping elsewhere remounts the
 * scene so that nothing replays by accident. Fixtures run in playing order per scenario and end
 * with "lab" pairs that isolate one cue.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { Ending } from "./Ending";
import { GameView } from "./GameView";
import type { Action, Observation, View } from "./game";
import states from "./previewViews.json";

type Fixture = {
  label: string; scenario: string; chamber: number; a: View; b: View;
  /** What each role observed of the step that led here, if anything. */
  observation: { a: Observation | null; b: Observation | null };
};
const fixtures = states as unknown as Fixture[];
const params = new URLSearchParams(window.location.search);

/** Renders one fixture view with controls to pick the state and the role and to step through them. */
export default function Preview() {
  const [index, setIndex] = useState(Math.min(Number(params.get("state") ?? 0), fixtures.length - 1));
  const [mount, setMount] = useState(0);
  /** Distinguishes every showing, so that replaying a step plays its observation again. */
  const [stamp, setStamp] = useState(1);
  const [role, setRole] = useState<"a" | "b">(params.get("role") === "b" ? "b" : "a");
  const [sent, setSent] = useState<Action | null>(null);
  const [enabled, setEnabled] = useState(params.get("disabled") === null);
  const last = useRef(index);

  /** Moves to fixture `to`; anything but the next fixture starts the scene afresh. */
  const goto = useCallback((to: number) => {
    const clamped = Math.max(0, Math.min(fixtures.length - 1, to));
    if (clamped !== last.current + 1 && clamped !== last.current) setMount((m) => m + 1);
    last.current = clamped;
    setIndex(clamped);
    setStamp((n) => n + 1);
  }, []);
  /** Plays the current step again: back one fixture, then forward. */
  const replay = useCallback(() => {
    const at = last.current;
    last.current = at - 1;
    setIndex(at - 1);
    setStamp((n) => n + 1);
    window.setTimeout(() => { last.current = at; setIndex(at); setStamp((n) => n + 1); }, 900);
  }, []);
  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      if (ev.target instanceof HTMLElement && ["INPUT", "SELECT", "TEXTAREA"].includes(ev.target.tagName)) return;
      if (ev.key === "ArrowRight") goto(last.current + 1);
      else if (ev.key === "ArrowLeft") goto(last.current - 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [goto]);

  if (params.has("ending")) return <Ending completion={{ rung: true, moves: 42, restarts: 1 }} />;
  const fixture = fixtures[index];
  return (
    <>
      <nav className="preview-bar" aria-label="Preview controls">
        <button onClick={() => goto(index - 1)} disabled={index === 0}>◀</button>
        <button onClick={() => goto(index + 1)} disabled={index === fixtures.length - 1}>▶</button>
        <button onClick={replay} disabled={index === 0}>↻</button>
        <select value={index} onChange={(e) => goto(Number(e.target.value))}>
          {fixtures.map((f, i) => <option key={i} value={i}>{i}: {f.label}</option>)}
        </select>
        <button onClick={() => setRole(role === "a" ? "b" : "a")}>Role {role.toUpperCase()}</button>
        <label><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} /> interactive</label>
        <code>{sent ? JSON.stringify(sent) : "no action sent"}</code>
      </nav>
      <GameView key={`${mount}${fixture.scenario}`} snapshot={{
        sessionId: "preview", role: role === "a" ? "A" : "B", recruitmentSource: null,
        view: fixture[role], availableActions: null, interactionEnabled: enabled,
        transition: index === 0 ? null : { id: stamp, observation: fixture.observation[role] ?? undefined },
        act: async (action) => { setSent(action); return { status: "superseded" }; }
      }} />
    </>
  );
}
