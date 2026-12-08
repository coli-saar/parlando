/**
 * ParticipantClient adapts the experiment's HTTP endpoints and socket messages to typed
 * participant state. It keeps the issued credential scoped to the experiment base URL and
 * requests transport-specific tickets. ParticipantConnection uses these operations to
 * reconcile a seat and lets the runtime render the server's role-specific state.
 */

interface ParticipantCreateResponse {
  participant_credential: string;
  participant_id: string;
}

export type PlayerRole = "A" | "B";

export type MessageInput = "text" | "voice_transcript";

export interface PlayerMessage {
  id: string;
  sender: PlayerRole;
  text: string;
  input: MessageInput;
  createdAt: string;
}

export interface PlayerPresence {
  connected?: boolean;
  audioReady?: boolean;
}

export type Presence = Partial<Record<PlayerRole, PlayerPresence>>;

/** The single communication channel available during live play. */
export type CommunicationMode = "typed" | "speech";

/** Participant-visible configuration supplied by the experiment. */
export interface ExperimentInfo {
  /** Human-readable name of the compiled game used for participant-facing identity. */
  gameName: string;
  /** Lifecycle state of the experiment selected by this client's route. */
  status: "inactive" | "testing" | "active" | "completed" | "archived";
  /** Institution operating the experiment, when the server exposes one. */
  institution?: string | null;
  participantInformationVersion?: string | null;
  participantInformationUrl?: string | null;
  consents: ConsentItem[];
  communication: { mode: CommunicationMode };
  recruitment?: RecruitmentInfo;
}

interface ExperimentResponse {
  game_name: string;
  experiment_status: ExperimentInfo["status"];
  institution?: string | null;
  participant_information_version?: string | null;
  participant_information_url?: string | null;
  consents: ConsentItem[];
  communication?: unknown;
  recruitment?: RecruitmentInfo;
}

/** @internal Decodes the required communication setting on a server response. */
export function decodeCommunication(
  value: unknown,
  response: "Experiment configuration" | "Replay"
): ExperimentInfo["communication"] {
  const mode = isRecord(value) ? value.mode : undefined;
  if (mode === "typed" || mode === "speech") return { mode };
  throw new Error(`${response} must specify communication.mode as "typed" or "speech".`);
}

/** Participant-visible recruitment behavior required during intake. */
export interface RecruitmentInfo {
  provider?: "direct" | "prolific";
  decline_url?: string | null;
  return_url?: string | null;
}

export interface ConsentItem {
  /** Optional landing-page overview; declarations still come from the full body. */
  summary?: string;
  id: string;
  title: string;
  /** Plain-text consent copy. */
  body: string;
  required: boolean;
}

/** Why an active participant is temporarily unable to interact. */
export type ParticipantPauseReason = {
  type: "partner_reconnecting";
  deadline_at: string;
};

/** Immutable recipient-specific consequence of one ended session. */
export interface ParticipantResult<TView = unknown, TCompletion = Record<string, unknown>> {
  outcome: ParticipantOutcome;
  reason: string;
  completion: TCompletion | null;
  final_view: TView | null;
  handoff: RecruitmentHandoff | null;
}

/** Canonical participant lifecycle shared with the server. */
export type ParticipantState<TView = unknown, TAction = unknown, TCompletion = Record<string, unknown>> =
  | { state: "registered" }
  | { state: "waiting"; recruitment_source?: "direct" | "prolific" | "local_preview"; public_session_id: string; role: PlayerRole; waiting_started_at: string; waiting_deadline_at: string; presence: Record<string, unknown> }
  | { state: "active"; recruitment_source?: "direct" | "prolific" | "local_preview"; public_session_id: string; role: PlayerRole; view: TView; available_actions: TAction[] | null; presence: Record<string, unknown>; idle_deadline_at: string }
  | { state: "paused"; recruitment_source?: "direct" | "prolific" | "local_preview"; public_session_id: string; role: PlayerRole; reason: ParticipantPauseReason; view: TView; available_actions: TAction[] | null; presence: Record<string, unknown>; idle_deadline_at: string }
  | { state: "ended"; public_session_id: string; role: PlayerRole; result: ParticipantResult<TView, TCompletion>; voice_ends_at?: string | null };

/** Applies a complete snapshot while rejecting impossible lifecycle jumps. */
export function reduceParticipantState<TView, TAction, TCompletion>(
  current: ParticipantState<TView, TAction, TCompletion> | null,
  next: ParticipantState<TView, TAction, TCompletion>
): ParticipantState<TView, TAction, TCompletion> {
  if (!current || current.state === next.state) return next;
  const transition = `${current.state}->${next.state}`;
  const allowed = new Set([
    "registered->waiting", "waiting->active", "waiting->ended",
    "active->paused", "active->ended", "paused->active", "paused->ended"
  ]);
  if (!allowed.has(transition)) throw new Error(`invalid participant transition ${transition}`);
  return next;
}

/** Decodes the participant snapshot shared by join, reconciliation, and leave responses. */
function readParticipantSnapshot<TView, TAction, TCompletion>(response: unknown): ParticipantState<TView, TAction, TCompletion> {
  if (!isRecord(response)) throw new Error("invalid participant state response");
  requireParticipantState<TView, TAction, TCompletion>(response.participant_state);
  return response.participant_state;
}

export interface ParticipantClientOptions {
  /** Experiment-scoped API root; defaults to the current browser route. */
  baseUrl?: string;
}

/** Provider-neutral consequence shown to one participant after a terminal session event. */
export type ParticipantOutcome =
  | "completed"
  | "left_waiting_room"
  | "left_game"
  | "connection_lost"
  | "partner_left"
  | "partner_unavailable"
  | "idle_limit_reached"
  | "technical_failure"
  | "lifetime_limit_reached";

/** Optional external recruitment handoff selected by the server. */
export interface RecruitmentHandoff {
  provider: "prolific";
  code: string;
  url: string;
}

/** Authenticated audio-channel parameters returned for one joined session. */
export interface AudioSessionPlan {
  enabled: boolean;
  websocketUrl: string | null;
  token: string | null;
  protocolVersion: number;
  sampleRateHz: number;
  channels: number;
  frameDurationMs: number;
  jitterBufferMs: number;
}

/** Authenticated one-use game-channel parameters returned for one joined session. */
export interface GameSessionPlan {
  websocketUrl: string;
  token: string;
}

interface AudioSessionResponse {
  enabled: boolean;
  websocket_url?: string | null;
  token?: string | null;
  protocol_version: number;
  sample_rate_hz: number;
  channels: number;
  frame_duration_ms: number;
  jitter_buffer_ms: number;
}

interface GameSessionResponse {
  websocket_url: string;
  token: string;
}

interface WirePlayerMessage {
  id: string;
  sender: PlayerRole;
  text: string;
  input: MessageInput;
  created_at: string;
}

/** @internal Wire messages consumed by the standard participant application. */
export type ServerMessage<
  TView = unknown,
  TAction = unknown,
  TCompletion = Record<string, unknown>,
  TObservation = unknown
> = { protocol_version: 3 } & (
  | {
      type: "participant_state";
      participant_state: ParticipantState<TView, TAction, TCompletion>;
    }
  | {
      type: "transition";
      public_session_id: string;
      /** The submission this transition accepts; present only in the submitter's copy. */
      submission_id: number | null;
      /** Present exactly when the game reported an observation for this role. */
      observation?: TObservation;
      view: TView;
      available_actions: TAction[] | null;
    }
  | { type: "message"; public_session_id: string; message: WirePlayerMessage }
  | { type: "presence"; public_session_id: string; presence: Record<string, unknown> }
  | {
      type: "voice_status";
      public_session_id: string;
      voice: {
        audioReady?: boolean;
        transcriptionReady?: boolean;
        transcriptionStatus?: string;
      };
    }
  | { type: "action_rejected"; public_session_id: string; code: string; submission_id: number }
  | { type: "error"; public_session_id: string; code: string; fatal: boolean }
);

/** @internal Decodes and validates one untrusted version-three game-channel message. */
export function decodeServerMessage<
  TView = unknown,
  TAction = unknown,
  TCompletion = Record<string, unknown>,
  TObservation = unknown
>(input: unknown): ServerMessage<TView, TAction, TCompletion, TObservation> {
  if (!isRecord(input) || input.protocol_version !== 3 || typeof input.type !== "string") {
    throw new Error("invalid participant protocol envelope");
  }
  switch (input.type) {
    case "participant_state":
      requireParticipantState(input.participant_state);
      break;
    case "transition":
      if (input.submission_id !== null && !isSubmissionId(input.submission_id)) throw new Error("invalid submission_id");
      requireField(input, "view");
      requireActions(input);
      break;
    case "message": {
      if (!isRecord(input.message)) throw new Error("invalid player message");
      requireString(input.message, "id");
      requireRole(input.message, "sender");
      requireString(input.message, "text");
      requireString(input.message, "created_at");
      if (input.message.input !== "text" && input.message.input !== "voice_transcript") {
        throw new Error("invalid player message input");
      }
      break;
    }
    case "presence":
      if (!isRecord(input.presence)) throw new Error("invalid presence payload");
      break;
    case "voice_status":
      if (!isRecord(input.voice)) throw new Error("invalid voice-status payload");
      for (const flag of ["audioReady", "transcriptionReady"]) {
        if (flag in input.voice && typeof input.voice[flag] !== "boolean") throw new Error(`invalid ${flag}`);
      }
      if ("transcriptionStatus" in input.voice && typeof input.voice.transcriptionStatus !== "string") throw new Error("invalid transcriptionStatus");
      break;
    case "action_rejected":
      requireString(input, "code");
      if (!isSubmissionId(input.submission_id)) throw new Error("invalid submission_id");
      break;
    case "error":
      requireString(input, "code");
      if (typeof input.fatal !== "boolean") throw new Error("invalid fatal flag");
      break;
    default:
      throw new Error(`unknown participant protocol message ${input.type}`);
  }
  if (input.type !== "participant_state") requireString(input, "public_session_id");
  return input as ServerMessage<TView, TAction, TCompletion, TObservation>;
}

/** Checks a client-assigned submission number echoed by the server. */
function isSubmissionId(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

/** Validates one complete participant-state snapshot. */
function requireParticipantState<TView, TAction, TCompletion>(value: unknown): asserts value is ParticipantState<TView, TAction, TCompletion> {
  if (!isRecord(value) || typeof value.state !== "string" || !["registered", "waiting", "active", "paused", "ended"].includes(value.state)) {
    throw new Error("invalid participant state");
  }
  if (value.state === "registered") return;
  requireString(value, "public_session_id");
  requireRole(value, "role");
  if (value.recruitment_source !== undefined && !["direct", "local_preview", "prolific"].some(source => source === value.recruitment_source)) throw new Error("invalid recruitment source");
  if (value.state === "waiting") {
    requireString(value, "waiting_started_at");
    requireString(value, "waiting_deadline_at");
    if (!isRecord(value.presence)) throw new Error("invalid participant presence");
    return;
  }
  if (value.state === "ended") {
    if (!isRecord(value.result)) throw new Error("invalid participant result");
    requireOutcome(value.result, "outcome");
    requireString(value.result, "reason");
    requireField(value.result, "completion");
    requireField(value.result, "final_view");
    if (value.result.handoff !== null && !isRecruitmentHandoff(value.result.handoff)) throw new Error("invalid recruitment handoff");
    if (value.voice_ends_at !== undefined && value.voice_ends_at !== null && typeof value.voice_ends_at !== "string") {
      throw new Error("invalid voice_ends_at");
    }
    return;
  }
  requireField(value, "view");
  requireString(value, "idle_deadline_at");
  requireActions(value);
  if (!isRecord(value.presence)) throw new Error("invalid participant presence");
  if (value.state === "paused") {
    if (!isRecord(value.reason) || value.reason.type !== "partner_reconnecting") throw new Error("invalid pause reason");
    requireString(value.reason, "deadline_at");
  }
}

/** Returns whether one untrusted value is a plain JSON object shape. */
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Requires one own field even when the game-specific value itself is null. */
function requireField(value: Record<string, unknown>, key: string): void {
  if (!Object.prototype.hasOwnProperty.call(value, key)) throw new Error(`missing ${key}`);
}

/** Requires one non-empty string field. */
function requireString(value: Record<string, unknown>, key: string): void {
  if (typeof value[key] !== "string" || value[key].length === 0) {
    throw new Error(`invalid ${key}`);
  }
}

/** Requires one exact two-player role. */
function requireRole(value: Record<string, unknown>, key: string): void {
  if (value[key] !== "A" && value[key] !== "B") throw new Error(`invalid ${key}`);
}

/** Requires one participant outcome from the stable provider-neutral vocabulary. */
function requireOutcome(value: Record<string, unknown>, key: string): void {
  const outcome = value[key];
  if (typeof outcome !== "string" || !["completed", "left_waiting_room", "left_game", "connection_lost", "partner_left", "partner_unavailable", "idle_limit_reached", "technical_failure", "lifetime_limit_reached"].includes(outcome)) {
    throw new Error(`invalid ${key}`);
  }
}

/** Validates a server-selected recruitment handoff without following it. */
function isRecruitmentHandoff(value: unknown): value is RecruitmentHandoff {
  return isRecord(value) && value.provider === "prolific" && typeof value.code === "string" && typeof value.url === "string";
}

/** Preserves the distinction between an unknown and an empty action catalogue. */
function requireActions(value: Record<string, unknown>): void {
  if (value.available_actions !== null && !Array.isArray(value.available_actions)) {
    throw new Error("invalid available_actions");
  }
}

/** @internal Resolves the default experiment-scoped API root. */
export function apiBase(): string {
  const experimentPath = window.location.pathname.match(/^\/e\/[^/]+/)?.[0] || "";
  return `${window.location.origin}${experimentPath}`;
}

/** @internal Adds a one-use credential to a game WebSocket URL. */
export function socketUrl(websocketUrl: string, token: string): string {
  const base = new URL(websocketUrl, window.location.origin);
  base.protocol = base.protocol === "https:" ? "wss:" : "ws:";
  base.searchParams.set("token", token);
  return base.toString();
}

export class ParticipantClient {
  private readonly baseUrl: string;
  private participantCredential: string | null = null;
  private participantRegistration: Record<string, unknown> | null = null;
  private registrationRequest: Promise<void> | null = null;

  /**
   * Returns a public study-document URL beneath this client's experiment API root.
   * Links use the configured server origin/path, including hosted game prefixes,
   * and contain no participant credentials or recruitment query parameters.
   */
  informationPageUrl(page: "participants" | "imprint" | "privacy"): string {
    return `${this.baseUrl.replace(/\/+$/, "")}/information/${page}/`;
  }

  /** Creates a managed client for one experiment-scoped API root. */
  constructor(options: ParticipantClientOptions = {}) {
    this.baseUrl = options.baseUrl ?? apiBase();
    this.participantCredential = readSessionCredential(this.baseUrl);
  }

  /** Returns whether this tab retains a credential suitable for reload recovery. */
  hasCredential(): boolean {
    return this.participantCredential !== null;
  }

  /** Reads the participant-visible experiment configuration. */
  async getExperiment(): Promise<ExperimentInfo> {
    const experiment = await this.get<ExperimentResponse>("/api/config");
    const communication = decodeCommunication(experiment?.communication, "Experiment configuration");
    return {
      gameName: experiment.game_name,
      status: experiment.experiment_status,
      institution: experiment.institution,
      participantInformationVersion: experiment.participant_information_version,
      participantInformationUrl: experiment.participant_information_url,
      consents: experiment.consents,
      communication,
      recruitment: experiment.recruitment
    };
  }

  /** Registers a participant and retains the returned credential inside this client. */
  async register(): Promise<void> {
    if (this.registrationRequest) return this.registrationRequest;
    this.participantRegistration ??= captureProlificIntakeParameters();
    this.registrationRequest = (async () => {
      const participant = await this.post<ParticipantCreateResponse>(
        "/api/participants",
        this.participantRegistration
      );
      this.participantCredential = participant.participant_credential;
      if (writeSessionCredential(this.baseUrl, participant.participant_credential)) {
        scrubProlificIntakeParameters();
      }
    })();
    try {
      await this.registrationRequest;
    } finally {
      this.registrationRequest = null;
    }
  }

  /** Records this participant's decisions for the experiment's consent items. */
  acceptConsents(decisions: Record<string, boolean>): Promise<void> {
    return this.postAuthenticated("/api/consent", { decisions });
  }

  /** Joins or reuses one session and returns the authoritative participant snapshot. */
  async join<TView = unknown, TAction = unknown, TCompletion = Record<string, unknown>>(): Promise<ParticipantState<TView, TAction, TCompletion>> {
    const response = await this.postAuthenticated<unknown>("/api/sessions", {});
    return readParticipantSnapshot<TView, TAction, TCompletion>(response);
  }

  /** Reconciles participant lifecycle independently of any WebSocket connection. */
  async getParticipantState<TView = unknown, TAction = unknown, TCompletion = Record<string, unknown>>(): Promise<ParticipantState<TView, TAction, TCompletion>> {
    const response = await this.getAuthenticated<unknown>("/api/participant-state");
    return readParticipantSnapshot<TView, TAction, TCompletion>(response);
  }

  /** Idempotently leaves a waiting, active, or paused session over reliable HTTP. */
  async leaveSession<TView = unknown, TAction = unknown, TCompletion = Record<string, unknown>>(sessionId: string): Promise<ParticipantState<TView, TAction, TCompletion>> {
    const response = await this.postAuthenticated<unknown>(`/api/sessions/${sessionId}/leave`, {});
    return readParticipantSnapshot<TView, TAction, TCompletion>(response);
  }

  /** Obtains an authenticated audio plan when a custom client needs voice transport. */
  async getAudioSession(sessionId: string): Promise<AudioSessionPlan> {
    const plan = await this.postAuthenticated<AudioSessionResponse>(`/api/sessions/${sessionId}/audio-session`, {});
    return {
      enabled: plan.enabled,
      websocketUrl: plan.websocket_url ?? null,
      token: plan.token ?? null,
      protocolVersion: plan.protocol_version,
      sampleRateHz: plan.sample_rate_hz,
      channels: plan.channels,
      frameDurationMs: plan.frame_duration_ms,
      jitterBufferMs: plan.jitter_buffer_ms
    };
  }

  /** Obtains an authenticated one-use game-channel plan for a custom client. */
  async getGameSession(sessionId: string): Promise<GameSessionPlan> {
    const plan = await this.postAuthenticated<GameSessionResponse>(`/api/sessions/${sessionId}/game-session`, {});
    return { websocketUrl: plan.websocket_url, token: plan.token };
  }

  /** @internal Records transport diagnostics for the standard participant application. */
  postVoiceDiagnostic(
    sessionId: string,
    event: string,
    metadata: Record<string, unknown> = {}
  ): void {
    try {
      void fetch(`${this.baseUrl}/api/sessions/${sessionId}/voice-diagnostics`, {
        method: "POST",
        headers: this.authHeaders(),
        body: JSON.stringify({
          event,
          metadata
        }),
        keepalive: true
      }).catch(() => undefined);
    } catch {
      // Diagnostics are best-effort and must never interrupt participant interaction.
    }
  }

  /** @internal Returns whether the current socket accepted one numbered action for sending. */
  sendAction<TAction>(socket: WebSocket | null, action: TAction, submissionId: number): boolean {
    if (socket?.readyState !== WebSocket.OPEN) return false;
    try {
      socket.send(JSON.stringify({ type: "action", action, submission_id: submissionId }));
      return true;
    } catch {
      // A close may race the ready-state check; the reconnect owner handles recovery.
      return false;
    }
  }

  /** @internal Returns whether the current socket accepted the message for sending. */
  sendMessage(socket: WebSocket | null, text: string): boolean {
    if (socket?.readyState !== WebSocket.OPEN) return false;
    try {
      socket.send(JSON.stringify({ type: "message", text }));
      return true;
    } catch {
      // A close may race the ready-state check; the reconnect owner handles recovery.
      return false;
    }
  }

  /** @internal Returns whether the current socket accepted one research log entry for sending. */
  sendLog(socket: WebSocket | null, text: string): boolean {
    if (socket?.readyState !== WebSocket.OPEN) return false;
    try {
      socket.send(JSON.stringify({ type: "log", text }));
      return true;
    } catch {
      // A close may race the ready-state check; logging is best-effort.
      return false;
    }
  }

  /** @internal Resolves the standard participant application's game-channel URL. */
  socketUrl(plan: GameSessionPlan): string {
    return socketUrl(plan.websocketUrl, plan.token);
  }

  private get<T>(path: string): Promise<T> {
    return checkedJson(fetch(`${this.baseUrl}${path}`));
  }

  private post<T>(path: string, body: unknown): Promise<T> {
    return checkedJson(
      fetch(`${this.baseUrl}${path}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body)
      })
    );
  }

  private postAuthenticated<T>(path: string, body: unknown): Promise<T> {
    return checkedJson(
      fetch(`${this.baseUrl}${path}`, {
        method: "POST",
        headers: this.authHeaders(),
        body: JSON.stringify(body)
      })
    );
  }

  private getAuthenticated<T>(path: string): Promise<T> {
    return checkedJson(fetch(`${this.baseUrl}${path}`, { headers: this.authHeaders() }));
  }

  private authHeaders(): Record<string, string> {
    const credential = this.participantCredential;
    if (!credential) throw new Error("No participant credential is available for this session.");
    return {
      "Content-Type": "application/json",
      Authorization: `Bearer ${credential}`
    };
  }
}

/** Captures the current Prolific launch identity without making the launch URL unrecoverable. */
function captureProlificIntakeParameters(): Record<string, unknown> {
  if (typeof window === "undefined") return {};
  const query = new URLSearchParams(window.location.search);
  const participantId = query.get("PROLIFIC_PID");
  const studyId = query.get("STUDY_ID");
  const sessionId = query.get("SESSION_ID");
  const prolificToken = query.get("prolific_token");
  if (!participantId && !studyId && !sessionId) return {};
  if (!participantId || !studyId || !sessionId) throw new Error("The Prolific link is missing required parameters.");
  return { prolific: { participant_id: participantId, study_id: studyId, session_id: sessionId, prolific_token: prolificToken } };
}

/** Removes recruitment identifiers only after the participant credential is recoverable on reload. */
function scrubProlificIntakeParameters(): void {
  if (typeof window === "undefined") return;
  const query = new URLSearchParams(window.location.search);
  for (const key of ["PROLIFIC_PID", "STUDY_ID", "SESSION_ID", "prolific_token"]) query.delete(key);
  const suffix = query.toString();
  window.history.replaceState(null, "", `${window.location.pathname}${suffix ? `?${suffix}` : ""}${window.location.hash}`);
}

/** Loads one tab-scoped participant credential while tolerating disabled browser storage. */
function readSessionCredential(baseUrl: string): string | null {
  if (typeof window === "undefined") return null;
  try {
    return window.sessionStorage.getItem(`parlando.participant.${baseUrl}`);
  } catch {
    return null;
  }
}

/** Persists one credential for this tab and confirms that a remounted client can recover it. */
function writeSessionCredential(baseUrl: string, credential: string): boolean {
  if (typeof window === "undefined") return false;
  try {
    const key = `parlando.participant.${baseUrl}`;
    window.sessionStorage.setItem(key, credential);
    return window.sessionStorage.getItem(key) === credential;
  } catch {
    return false;
  }
}

/** @internal Converts a wire message into the small public player-message value. */
export function playerMessage(message: WirePlayerMessage): PlayerMessage {
  return {
    id: message.id,
    sender: message.sender,
    text: message.text,
    input: message.input,
    createdAt: message.created_at
  };
}

/** Normalizes untrusted presence JSON onto the two public player roles. */
function normalizePresence(presence: Record<string, unknown> | undefined): Presence {
  const normalized: Presence = {};
  for (const role of ["A", "B"] as const) {
    const value = presence?.[role];
    if (typeof value !== "object" || value === null) continue;
    const record = value as Record<string, unknown>;
    normalized[role] = {
      connected: Boolean(record.connected),
      audioReady: Boolean(record.audioReady)
    };
  }
  return normalized;
}

/** @internal Decodes one HTTP response for the browser client. */
export async function checkedJson<T>(responsePromise: Promise<Response> | Response): Promise<T> {
  const response = await responsePromise;
  if (!response.ok) {
    const detail = await response.text();
    throw new Error(detail || `Request failed with ${response.status}`);
  }
  if (response.status === 204 || response.headers.get("Content-Length") === "0") {
    return undefined as T;
  }
  const text = await response.text();
  if (!text) return undefined as T;
  try {
    return JSON.parse(text) as T;
  } catch {
    throw new Error(`Response contained invalid JSON (${response.status})`);
  }
}
