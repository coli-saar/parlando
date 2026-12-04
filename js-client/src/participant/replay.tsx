/**
 * The startup shell accepts a same-origin administrator replay address and passes it to
 * ReplayApp. Only the current loader may publish a response or error. ReplayPlayer advances
 * through recorded game times and sends the selected role's read-only frames to the same
 * renderer used for live play.
 */

import { useEffect, useState, type ReactNode } from "react";
import { decodeCommunication, type PlayerRole } from "../protocol.js";
import { type CommunicationPlacement, type GameSnapshot, type SessionReplay } from "./types.js";
import { CommunicationContext, CommunicationWidget } from "./communicationWidget.js";
import { errorMessage } from "../helpers.js";

/** Returns the path and query of a same-origin administrator endpoint. An absent,
 * malformed or out-of-scope address leaves the application in participant mode. */
export function replayRequestUrl(): string | null {
  if (typeof window === "undefined") return null;
  const value = new URLSearchParams(window.location.search).get("parlandoReplay");
  if (!value) return null;
  let url: URL;
  try {
    url = new URL(value, window.location.origin);
  } catch {
    return null;
  }
  if (url.origin !== window.location.origin || !url.pathname.startsWith("/api/admin/")) return null;
  return `${url.pathname}${url.search}`;
}

/** Loads an administrator replay without entering any participant lifecycle. */
export function ReplayApp<TView, TAction, TCompletion, TObservation = unknown>({
  replayUrl,
  renderGame,
  communicationPlacement
}: {
  replayUrl: string;
  communicationPlacement?: CommunicationPlacement;
  renderGame(snapshot: GameSnapshot<TView, TAction, TObservation>): ReactNode;
}) {
  const [replay, setReplay] = useState<SessionReplay<TView, TAction, TCompletion, TObservation> | null>(null);
  const [error, setReplayError] = useState("");
  useEffect(() => {
    let active = true;
    void fetch(replayUrl)
      .then(async (response) => {
        if (!response.ok) throw new Error(await response.text());
        const value = await response.json() as SessionReplay<TView, TAction, TCompletion, TObservation>;
        const communication = decodeCommunication(value?.communication, "Replay");
        return { ...value, communication };
      })
      .then((value) => { if (active) setReplay(value); })
      .catch((caught) => { if (active) setReplayError(errorMessage(caught, "Could not load replay.")); });
    return () => { active = false; };
  }, [replayUrl]);
  if (error) return <section className="parlando-replay-error" role="alert">{error}</section>;
  if (!replay) return <section className="parlando-replay-loading" role="status">Loading replay…</section>;
  return <ReplayPlayer replay={replay} renderGame={renderGame} communicationPlacement={communicationPlacement} />;
}

/** Renders one recorded session through the same game surface used during live play. */
export function ReplayPlayer<TView, TAction, TCompletion = Record<string, unknown>, TObservation = unknown>({
  replay,
  renderGame,
  communicationPlacement = "default"
}: {
  replay: SessionReplay<TView, TAction, TCompletion, TObservation>;
  communicationPlacement?: CommunicationPlacement;
  renderGame(snapshot: GameSnapshot<TView, TAction, TObservation>): ReactNode;
}) {
  const [role, setRole] = useState<PlayerRole>("A");
  const [position, setPosition] = useState(0);
  const [playing, setPlaying] = useState(false);
  const frames = replay.roles[role] ?? [];
  const safePosition = Math.min(position, Math.max(0, frames.length - 1));
  const frame = frames[safePosition];
  useEffect(() => {
    if (!playing || !frame || safePosition >= frames.length - 1) {
      if (playing && safePosition >= frames.length - 1) setPlaying(false);
      return;
    }
    const delay = Math.max(100, frames[safePosition + 1].game_time_ms - frame.game_time_ms);
    const timer = window.setTimeout(() => setPosition((current) => current + 1), delay);
    return () => window.clearTimeout(timer);
  }, [frame, frames, playing, safePosition]);
  if (!frame) return <section className="parlando-replay-error" role="alert">This replay has no frames.</section>;
  const snapshot: GameSnapshot<TView, TAction, TObservation> = {
    sessionId: replay.public_session_id,
    role,
    recruitmentSource: null,
    view: frame.view,
    transition: frame.transition && { ...frame.transition, id: frame.event_index },
    availableActions: frame.available_actions,
    interactionEnabled: false,
    act: () => Promise.resolve({ status: "superseded" }),
    log: () => false
  };
  return (
    <div className="parlando-replay">
      <style>{`.parlando-replay{min-height:100%;padding-bottom:6.5rem}.parlando-replay-communication{position:fixed;z-index:999;top:1rem;right:1rem;width:min(20rem,calc(100vw - 2rem));--parlando-communication-background:var(--parlando-replay-background,rgba(20,24,31,.96));--parlando-communication-color:var(--parlando-replay-color,#fff);--parlando-communication-border:var(--parlando-replay-border,#68707c)}.parlando-replay-controls{position:fixed;z-index:1000;left:50%;bottom:1rem;transform:translateX(-50%);display:grid;grid-template-columns:auto auto auto minmax(12rem,32rem) auto;gap:.6rem;align-items:center;width:min(54rem,calc(100vw - 2rem));padding:.8rem 1rem;border:1px solid var(--parlando-replay-border,#68707c);border-radius:.8rem;background:var(--parlando-replay-background,rgba(20,24,31,.96));color:var(--parlando-replay-color,#fff);box-shadow:0 .6rem 2rem rgba(0,0,0,.3)}.parlando-replay-controls button,.parlando-replay-controls select{font:inherit}.parlando-replay-controls input{width:100%}.parlando-replay-time{font-variant-numeric:tabular-nums;white-space:nowrap}@media(max-width:640px){.parlando-replay-controls{grid-template-columns:auto auto auto 1fr;}.parlando-replay-controls select{grid-column:1/-1}.parlando-replay-time{display:none}}`}</style>
      <CommunicationContext.Provider value={{ mode: replay.communication.mode, replay: frame.conversation }}>
        <div aria-disabled="true" className="parlando-replay-surface" inert>{renderGame(snapshot)}</div>
        {communicationPlacement === "default" && frame.conversation.length > 0 && <CommunicationWidget className="parlando-replay-communication" />}
      </CommunicationContext.Provider>
      <nav className="parlando-replay-controls" aria-label="Replay timeline">
        <button aria-label="Previous event" disabled={safePosition === 0} onClick={() => { setPlaying(false); setPosition(safePosition - 1); }} type="button">←</button>
        <button aria-label={playing ? "Pause replay" : "Play replay"} onClick={() => { if (safePosition >= frames.length - 1) setPosition(0); setPlaying((value) => !value); }} type="button">{playing ? "Pause" : "Play"}</button>
        <button aria-label="Next event" disabled={safePosition >= frames.length - 1} onClick={() => { setPlaying(false); setPosition(safePosition + 1); }} type="button">→</button>
        <input aria-label="Replay event" max={Math.max(0, frames.length - 1)} min={0} onChange={(event) => { setPlaying(false); setPosition(Number(event.target.value)); }} type="range" value={safePosition} />
        <span className="parlando-replay-time">{Math.round(frame.game_time_ms / 100) / 10}s · {safePosition + 1}/{frames.length}</span>
        <select aria-label="Replay viewpoint" onChange={(event) => setRole(event.target.value as PlayerRole)} value={role}>
          <option value="A">Player A view</option>
          <option value="B">Player B view</option>
        </select>
      </nav>
    </div>
  );
}
