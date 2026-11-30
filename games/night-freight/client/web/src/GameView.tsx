/**
 * Game view: lays out the planning screen, the replay film and the scenario-done
 * screen for one participant.
 *
 * Owns the single 3D world (created once per map and shown only while a film
 * plays, including the events list at its end), the choice between the three
 * layouts, and the wiring between the view and the replay player. Planning is
 * the symbolic `PlanScreen`; the 3D scene is not shown then, but its stage stays
 * laid out at film size off-screen and renders for a moment after it is built, so
 * the scene is warm (shaders compiled) when the first film starts. The communication
 * widget stays at one place in the React tree and the stylesheet moves it: beside
 * the Run bar in speech mode, in a right-hand column in typed mode. Everything
 * shown comes from `snapshot.view`; the only local state is presentation (the live
 * replay overlay data, sound mute). The game reports no observations, so
 * `snapshot.transition` is never read, and the partner's note edits never reach
 * this client at all. Rejected actions are reported by the participant shell and
 * need no local handling: the view stays authoritative.
 */
import { useEffect, useRef, useState } from "react";
import { CommunicationWidget } from "@coli-saar/parlando-client/react";
import { ScenarioDone } from "./briefing/ScenarioDone";
import { TutorialFilmHint } from "./briefing/Tutorial";
import { PlanScreen } from "./notes/PlanScreen";
import { ReplayOverlay } from "./replay/ReplayOverlay";
import { ReplayPlayer, type ReplayView } from "./replay/player";
import { Timeline } from "./replay/timeline";
import type { NightFreightWorld } from "./scene/world";
import { stationName, type Action, type Trace, type View } from "./game";

/** What the participant runtime hands to the game. */
export interface Snapshot {
  view: View;
  interactionEnabled: boolean;
  act(action: Action): Promise<unknown>;
}

const muteKey = "night-freight.muted";

/** Reads the stored sound preference without failing in private windows. */
function readMuted(): boolean {
  try { return localStorage.getItem(muteKey) === "1"; } catch { return false; }
}

/** How long the standing world keeps rendering after it is built, in milliseconds. */
const WARM_UP_MS = 2500;

/** A trace with no events: the standing world, rendered to warm the scene before a film. */
function standingTrace(o: View): Trace {
  return {
    initial: {
      hour: o.map.start_hour,
      engines: o.map.engines.map((e) => ({ id: e.id, station: e.station, capacity: 3, available_from: e.available_from ?? 0, arrived_at: 0, failed: e.failed })),
      cars: o.briefing.type === "freight" ? o.briefing.cars : [],
      orders: []
    },
    events: [], end_hour: o.map.start_hour, orders: [], success: false
  };
}

/** The whole participant-facing game. */
export function GameView({ snapshot }: { snapshot: Snapshot }) {
  const o = snapshot.view;
  const canvas = useRef<HTMLCanvasElement>(null);
  const stage = useRef<HTMLDivElement>(null);
  const [world, setWorld] = useState<NightFreightWorld | null>(null);
  const [sceneState, setSceneState] = useState<"loading" | "ready" | "unavailable">("loading");
  const [muted, setMuted] = useState(readMuted);
  const [view, setView] = useState<ReplayView | null>(null);
  const player = useRef<ReplayPlayer | null>(null);
  const playing = useRef<string | null>(null);
  const finishedFor = useRef<string | null>(null);
  const actRef = useRef(snapshot.act);
  actRef.current = snapshot.act;
  const mapKey = JSON.stringify([o.map.stations, o.map.edges]);

  // Create the world once per map; it lives for the whole scenario sequence.
  useEffect(() => {
    let created: NightFreightWorld | null = null;
    let cancelled = false;
    void import("./scene/world").then(({ NightFreightWorld }) => {
      if (cancelled || !canvas.current) return;
      try {
        created = new NightFreightWorld(canvas.current, o.map);
        created.sound.setMuted(readMuted());
        setWorld(created);
        setSceneState("ready");
      } catch (error) {
        console.error("3D scene unavailable", error);
        setSceneState("unavailable");
      }
    });
    return () => { cancelled = true; player.current?.stop(); player.current = null; playing.current = null; created?.dispose(); setWorld(null); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mapKey]);

  const geo = world?.geo ?? null;
  const run = o.last_run;
  const runKey = run ? `${o.scenario_index}:${run.number}:${run.act}` : null;
  const watching = o.phase === "replaying" && run !== null && !o.replay_finished.me;

  // Play the film while watching; stop it and clear the stage when the player leaves the film.
  useEffect(() => {
    if (!world || !geo) return;
    if (watching && run && runKey) {
      if (playing.current === runKey) return;
      world.setRendering(true);
      player.current?.stop();
      playing.current = runKey;
      world.setHourOverride(null);
      const order = o.map.engines.map((e) => e.id);
      player.current = new ReplayPlayer(world, run, geo, order, (id) => stationName(o.map, id), setView, () => {
        // A successful film acknowledges itself at its end; other films wait for the button.
        if (!player.current?.film.needsAcknowledge && finishedFor.current !== runKey) {
          finishedFor.current = runKey;
          actRef.current({ type: "replay_finished" });
        }
      });
      return;
    }
    if (playing.current !== null) {
      player.current?.stop();
      player.current = null; playing.current = null; setView(null);
      world.setTicker(null);
      world.clearStock();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [world, geo, watching, runKey]);

  useEffect(() => { world?.sound.setMuted(muted); try { localStorage.setItem(muteKey, muted ? "1" : "0"); } catch { /* preference not stored */ } }, [world, muted]);
  useEffect(() => {
    if (!world || !stage.current) return;
    const ro = new ResizeObserver(() => world.engine.resize());
    ro.observe(stage.current);
    return () => ro.disconnect();
  }, [world]);

  // While the player plans, the stage is off-screen at film size. Render the standing world for a
  // moment so the scene is warm when a film starts, then stop rendering until the next film.
  useEffect(() => {
    if (!world || !geo || watching) return;
    world.setRendering(true);
    world.setHourOverride(9.5);
    world.useOverview();
    world.cut();
    world.showFrame(new Timeline(standingTrace(o), geo, o.map.engines.map((e) => e.id)).evaluate(o.map.start_hour), 0);
    const stop = window.setTimeout(() => world.setRendering(false), WARM_UP_MS);
    return () => window.clearTimeout(stop);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [world, geo, watching]);

  const enabled = snapshot.interactionEnabled && o.phase === "planning";
  const tutorial = o.scenario_id === "tutorial";
  const mode = watching ? "replaying" : o.phase === "scenario_done" || o.phase === "finished" ? "done" : "planning";
  const waitingPartnerFilm = o.phase === "replaying" && o.replay_finished.me;

  return (
    <main className={`nf-game nf-mode-${mode}`} onPointerDown={() => world?.sound.resume()}>
      <div className="nf-stage" ref={stage}>
        <canvas ref={canvas} className="nf-canvas" aria-label="Railway view" />
        {sceneState === "loading" && <div className="nf-stage-note">Loading the railway…</div>}
        {sceneState === "unavailable" && <div className="nf-stage-note">The 3D view is not available in this browser. You can still plan and run.</div>}
        <div className="nf-stage-title">
          <span className="nf-title">{o.scenario_title}</span>
          <span className="nf-tag">Scenario {o.scenario_index + 1}/{o.scenario_count}</span>
          <span className="nf-tag">Run {Math.min(o.runs_used, o.max_runs)} of {o.max_runs}</span>
          {o.act === 2 && <span className="nf-tag nf-tag-alert">Replanning after the disruption</span>}
          <span className="nf-tag nf-role">You are {o.role === "freight" ? "Freight" : "Routing"}</span>
        </div>
        <button type="button" className="nf-mute" aria-pressed={muted} onClick={() => setMuted(!muted)} title="Sound">{muted ? "Sound off" : "Sound on"}</button>
        {watching && view && geo && (
          <>
            <ReplayOverlay view={view} geo={geo} map={o.map} run={run} onBack={() => {
              if (runKey && finishedFor.current !== runKey) { finishedFor.current = runKey; snapshot.act({ type: "replay_finished" }); }
            }} />
            {tutorial && !view.ended && <TutorialFilmHint />}
          </>
        )}
      </div>
      {mode === "planning" && <PlanScreen view={o} enabled={enabled} waitingPartnerFilm={waitingPartnerFilm} act={snapshot.act} />}
      {mode === "done" && (
        o.phase === "scenario_done"
          ? <ScenarioDone view={o} enabled={snapshot.interactionEnabled} act={snapshot.act} />
          : <section className="nf-done"><h2>That was the last scenario</h2><p className="nf-muted">Waiting for the session to finish…</p></section>
      )}
      <div className="nf-dialogue"><CommunicationWidget /></div>
    </main>
  );
}
