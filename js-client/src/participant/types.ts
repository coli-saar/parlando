/**
 * These types define the boundary between framework-owned session state and a game's React
 * renderer. Live play supplies one role's GameSnapshot and an action callback. Replay adapts
 * recorded frames for the selected role to the same renderer with interaction disabled.
 */

import { type ReactNode } from "react";
import { type CommunicationMode, type PlayerMessage, type PlayerRole } from "../protocol.js";

/** The latest transition this role perceived, as delivered with its view. */
export interface GameTransition<TObservation> {
  /** Client-local sequence number, distinct for every delivered transition. */
  id: number;
  /** Present exactly when the game reported an observation for this role. */
  observation?: TObservation;
}

/**
 * The result of one `act` call. `superseded` means the action was not sent or its
 * connection was replaced before an answer arrived; the next view is authoritative.
 */
export type ActResult<TObservation> =
  | { status: "accepted"; observation?: TObservation }
  | { status: "rejected"; code: string }
  | { status: "superseded" };

/**
 * A role-specific view of the live game and its available interactions.
 *
 * `view` is what the role is entitled to know now. `transition` describes the last
 * transition this role perceived: a game reports what the role noticed through its
 * observation, and never shows the submitted action itself.
 */
export interface GameSnapshot<TView, TAction, TObservation = unknown> {
  sessionId: string;
  role: PlayerRole;
  /** Server-reported admission source for this seat, or null during replay or when unavailable. */
  recruitmentSource: "direct" | "local_preview" | "prolific" | null;
  view: TView;
  /** Most recent perceived transition, or null for an initial or resynchronized view. */
  transition: GameTransition<TObservation> | null;
  availableActions: TAction[] | null;
  interactionEnabled: boolean;
  /** Submits an action and resolves once the server accepts or rejects it. */
  act(action: TAction): Promise<ActResult<TObservation>>;
  /**
   * Writes free text to the session's research log at any time during play, attributed to this
   * participant (`source: "client"`) and stamped with the server's game clock on arrival. It changes
   * no game state, reaches no other player, and has no reply. Returns false when the game socket is
   * not connected (the entry is then dropped, not queued) and in replays. Entries share the
   * session's log limits: 64 KiB per entry, 8 MiB per session.
   */
  log(text: string): boolean;
}

/** Places the communication widget in the standard layout or inside the game renderer. */
export type CommunicationPlacement = "default" | "game";

/** Supplies game rendering and optional experiment server location. */
export interface ParticipantAppProps<TView, TAction, TCompletion = Record<string, unknown>, TObservation = unknown> {
  renderGame(snapshot: GameSnapshot<TView, TAction, TObservation>): ReactNode;
  /** Renders game-specific public success content inside the standard terminal shell. */
  renderCompletion?(completion: TCompletion): ReactNode;
  /** Choose "game" to render CommunicationWidget inside renderGame. Defaults to "default". */
  communicationPlacement?: CommunicationPlacement;
  baseUrl?: string;
}

/**
 * One authoritative point on a reconstructed session timeline. A role's frames include only
 * the transitions that role was notified of, with the observation it received.
 */
export interface ReplayFrame<TView, TAction, TCompletion = Record<string, unknown>, TObservation = unknown> {
  event_index: number;
  game_time_ms: number;
  view: TView;
  available_actions: TAction[] | null;
  transition: { observation?: TObservation } | null;
  conversation: PlayerMessage[];
  completion: TCompletion | null;
}

/** Complete administrator replay payload containing both role-specific views. */
export interface SessionReplay<TView, TAction, TCompletion = Record<string, unknown>, TObservation = unknown> {
  experiment_id: string;
  session_id: number;
  public_session_id: string;
  communication: { mode: CommunicationMode };
  compatibility: { state: string; action: string; rules: string };
  roles: Record<PlayerRole, ReplayFrame<TView, TAction, TCompletion, TObservation>[]>;
}
