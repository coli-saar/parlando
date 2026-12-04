import { afterEach, describe, expect, it, vi } from "vitest";
import fixtures from "../../proto/participant_protocol_v3.fixtures.json";
import { apiBase, checkedJson, decodeServerMessage, ParticipantClient, playerMessage, reduceParticipantState, socketUrl, type ServerMessage } from "./protocol";

/** Creates an externally resolvable response promise for request-order races. */
function deferredResponse(): { promise: Promise<Response>; resolve: (response: Response) => void } {
  let resolve!: (response: Response) => void;
  const promise = new Promise<Response>((resolvePromise) => {
    resolve = resolvePromise;
  });
  return { promise, resolve };
}

/** Creates one valid direct participant response. */
function participantResponse(id: string, credential: string): Response {
  return new Response(JSON.stringify({
    participant_credential: credential,
    participant_id: `research-${id}`
  }), { status: 200 });
}

describe("ParticipantClient room helpers", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("resolves experiment-relative WebSocket paths against the current origin", () => {
    vi.stubGlobal("window", { location: { origin: "https://study.example" } });

    expect(socketUrl("/e/pilot/ws/game/ROOM1", "ticket")).toBe(
      "wss://study.example/e/pilot/ws/game/ROOM1?token=ticket"
    );
  });

  it("derives API scope from only the leading experiment route", () => {
    vi.stubGlobal("window", {
      location: {
        origin: "https://study.example:8443",
        pathname: "/e/pilot/api/nested"
      }
    });
    expect(apiBase()).toBe("https://study.example:8443/e/pilot");

    window.location.pathname = "/unscoped";
    expect(apiBase()).toBe("https://study.example:8443");
  });

  it("replaces existing tokens and preserves unrelated WebSocket query parameters", () => {
    vi.stubGlobal("window", { location: { origin: "http://[::1]:8080" } });
    expect(socketUrl("/socket?mode=test&token=old#fragment", "a token")).toBe(
      "ws://[::1]:8080/socket?mode=test&token=a+token#fragment"
    );
  });

  it("creates a direct room for a participant", async () => {
    const fetchMock = vi.spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(new Response(JSON.stringify({
        participant_credential: "credential-1",
        participant_id: "research-1"
      }), { status: 200, headers: { "Content-Type": "application/json" } }))
      .mockResolvedValueOnce(new Response(
        JSON.stringify({ participant_state: {
          state: "waiting", public_session_id: "ROOM1", role: "A", waiting_started_at: "2026-01-01T00:00:00Z", waiting_deadline_at: "2026-01-01T00:05:00Z", presence: {}
        } }),
        { status: 200, headers: { "Content-Type": "application/json" } }
      )
    );
    const client = new ParticipantClient({ baseUrl: "http://server.test" });

    await client.register();
    const room = await client.join();

    expect(room).toMatchObject({ state: "waiting", public_session_id: "ROOM1", role: "A" });
    expect(fetchMock).toHaveBeenLastCalledWith("http://server.test/api/sessions", {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: "Bearer credential-1" },
      body: JSON.stringify({})
    });
  });

  it.each([undefined, { mode: "voice" }])("rejects invalid experiment communication %j", async (communication) => {
    vi.spyOn(globalThis, "fetch").mockResolvedValueOnce(Response.json({ communication }));
    const client = new ParticipantClient({ baseUrl: "http://server.test" });
    await expect(client.getExperiment()).rejects.toThrow(
      'Experiment configuration must specify communication.mode as "typed" or "speech".'
    );
  });

  it("runs the supported experiment, consent, audio, and game-plan lifecycle", async () => {
    const fetchMock = vi.spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(new Response(JSON.stringify({
        game_name: "Tiny Game",
        experiment_status: "active",
        consents: [],
        communication: { mode: "speech" }
      }), { status: 200 }))
      .mockResolvedValueOnce(participantResponse("one", "credential-1"))
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({
        enabled: true,
        websocket_url: "/ws/audio/ROOM1",
        token: "audio-ticket",
        protocol_version: 1,
        sample_rate_hz: 24_000,
        channels: 1,
        frame_duration_ms: 20,
        jitter_buffer_ms: 100
      }), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({
        websocket_url: "/ws/game/ROOM1",
        token: "ticket"
      }), { status: 200 }));
    const client = new ParticipantClient({ baseUrl: "http://server.test" });

    await expect(client.getExperiment()).resolves.toMatchObject({ gameName: "Tiny Game", status: "active", communication: { mode: "speech" } });
    await client.register();
    await client.acceptConsents({ research: true });
    await expect(client.getAudioSession("ROOM1")).resolves.toEqual({
      enabled: true,
      websocketUrl: "/ws/audio/ROOM1",
      token: "audio-ticket",
      protocolVersion: 1,
      sampleRateHz: 24_000,
      channels: 1,
      frameDurationMs: 20,
      jitterBufferMs: 100
    });
    await expect(client.getGameSession("ROOM1")).resolves.toEqual({
      websocketUrl: "/ws/game/ROOM1",
      token: "ticket"
    });

    expect(fetchMock).toHaveBeenNthCalledWith(3, "http://server.test/api/consent", {
      method: "POST",
      headers: { "Content-Type": "application/json", Authorization: "Bearer credential-1" },
      body: JSON.stringify({ decisions: { research: true } })
    });
  });

  it("commits leave over HTTP and returns the terminal participant snapshot", async () => {
    const fetchMock = vi.spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(participantResponse("one", "credential-1"))
      .mockResolvedValueOnce(new Response(JSON.stringify({ participant_state: {
        state: "ended", public_session_id: "ROOM1", role: "A",
        result: { outcome: "left_game", reason: "participant_left", completion: null, final_view: {}, handoff: null }
      } }), { status: 200 }));
    const client = new ParticipantClient({ baseUrl: "http://server.test" });
    await client.register();

    await expect(client.leaveSession("ROOM1")).resolves.toMatchObject({ state: "ended" });
    expect(fetchMock).toHaveBeenLastCalledWith("http://server.test/api/sessions/ROOM1/leave", expect.objectContaining({ method: "POST" }));
  });

  it("drops actions, chat and log entries on non-open or concurrently closing sockets", () => {
    vi.stubGlobal("WebSocket", { OPEN: 1 });
    const client = new ParticipantClient({ baseUrl: "http://server.test" });
    const closedSend = vi.fn();
    const throwingSend = vi.fn(() => { throw new Error("closed concurrently"); });

    expect(client.sendAction({ readyState: 3, send: closedSend } as unknown as WebSocket, {}, 0)).toBe(false);
    expect(client.sendAction({ readyState: 1, send: throwingSend } as unknown as WebSocket, {}, 1)).toBe(false);
    expect(() => client.sendMessage({ readyState: 1, send: throwingSend } as unknown as WebSocket, "hi")).not.toThrow();
    expect(client.sendLog({ readyState: 3, send: closedSend } as unknown as WebSocket, "note")).toBe(false);
    expect(client.sendLog({ readyState: 1, send: throwingSend } as unknown as WebSocket, "note")).toBe(false);
    expect(closedSend).not.toHaveBeenCalled();
    expect(throwingSend).toHaveBeenCalledTimes(3);
    const openSend = vi.fn();
    expect(client.sendLog({ readyState: 1, send: openSend } as unknown as WebSocket, "intro shown")).toBe(true);
    expect(openSend).toHaveBeenCalledWith(JSON.stringify({ type: "log", text: "intro shown" }));
  });

  it("coalesces concurrent registration calls into one participant lifecycle", async () => {
    const registration = deferredResponse();
    vi.spyOn(globalThis, "fetch")
      .mockImplementationOnce(() => registration.promise)
      .mockResolvedValueOnce(new Response(JSON.stringify({ participant_state: { state: "waiting", public_session_id: "room", role: "A", waiting_started_at: "2026-01-01T00:00:00Z", waiting_deadline_at: "2026-01-01T00:05:00Z", presence: {} } }), { status: 200 }));
    const client = new ParticipantClient({ baseUrl: "http://server.test" });

    const firstRequest = client.register();
    const concurrentRequest = client.register();
    registration.resolve(participantResponse("one", "one-credential"));
    await Promise.all([firstRequest, concurrentRequest]);
    await client.join();

    expect(fetch).toHaveBeenCalledTimes(2);
    expect(fetch).toHaveBeenLastCalledWith("http://server.test/api/sessions", expect.objectContaining({
      headers: expect.objectContaining({ Authorization: "Bearer one-credential" })
    }));
  });

  it("rejects authenticated calls before participant creation", async () => {
    const client = new ParticipantClient({ baseUrl: "http://server.test" });
    await expect(client.join()).rejects.toThrow("No participant credential");
  });

  it("retains an established credential when a later registration fails", async () => {
    vi.spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(participantResponse("stable", "stable-credential"))
      .mockRejectedValueOnce(new TypeError("network unavailable"))
      .mockResolvedValueOnce(new Response(JSON.stringify({ participant_state: { state: "waiting", public_session_id: "room", role: "A", waiting_started_at: "2026-01-01T00:00:00Z", waiting_deadline_at: "2026-01-01T00:05:00Z", presence: {} } }), { status: 200 }));
    const client = new ParticipantClient({ baseUrl: "http://server.test" });

    await client.register();
    await expect(client.register()).rejects.toThrow("network unavailable");
    await client.join();

    expect(fetch).toHaveBeenLastCalledWith("http://server.test/api/sessions", expect.objectContaining({
      headers: expect.objectContaining({ Authorization: "Bearer stable-credential" })
    }));
  });

  it("keeps Prolific parameters until registration is safely recoverable", async () => {
    const replaceState = vi.fn();
    const stored = new Map<string, string>();
    vi.stubGlobal("window", {
      history: { replaceState },
      location: {
        hash: "",
        origin: "http://server.test",
        pathname: "/e/pilot/",
        search: "?PROLIFIC_PID=TESTPERSON&STUDY_ID=pilot-study&SESSION_ID=TESTSUBMISSION"
      },
      sessionStorage: {
        getItem: vi.fn((key: string) => stored.get(key) ?? null),
        setItem: vi.fn((key: string, value: string) => stored.set(key, value))
      }
    });
    const fetchMock = vi.spyOn(globalThis, "fetch")
      .mockRejectedValueOnce(new TypeError("network unavailable"))
      .mockResolvedValueOnce(participantResponse("retry", "retry-credential"));
    const client = new ParticipantClient({ baseUrl: "http://server.test/e/pilot" });

    await expect(client.register()).rejects.toThrow("network unavailable");
    expect(replaceState).not.toHaveBeenCalled();
    await client.register();

    const expectedBody = JSON.stringify({ prolific: {
      participant_id: "TESTPERSON",
      study_id: "pilot-study",
      session_id: "TESTSUBMISSION",
      prolific_token: null
    } });
    expect(fetchMock).toHaveBeenNthCalledWith(1, "http://server.test/e/pilot/api/participants", expect.objectContaining({ body: expectedBody }));
    expect(fetchMock).toHaveBeenNthCalledWith(2, "http://server.test/e/pilot/api/participants", expect.objectContaining({ body: expectedBody }));
    expect(replaceState).toHaveBeenCalledOnce();
    expect(stored.get("parlando.participant.http://server.test/e/pilot")).toBe("retry-credential");
  });

  it("lets a remounted client recover a launch interrupted before registration completed", async () => {
    const replaceState = vi.fn();
    const stored = new Map<string, string>();
    vi.stubGlobal("window", {
      history: { replaceState },
      location: {
        hash: "",
        origin: "http://server.test",
        pathname: "/e/pilot/",
        search: "?PROLIFIC_PID=TESTPERSON&STUDY_ID=pilot-study&SESSION_ID=TESTSUBMISSION"
      },
      sessionStorage: {
        getItem: vi.fn((key: string) => stored.get(key) ?? null),
        setItem: vi.fn((key: string, value: string) => stored.set(key, value))
      }
    });
    vi.spyOn(globalThis, "fetch")
      .mockRejectedValueOnce(new TypeError("document was interrupted"))
      .mockResolvedValueOnce(participantResponse("reloaded", "reloaded-credential"));

    const interrupted = new ParticipantClient({ baseUrl: "http://server.test/e/pilot" });
    await expect(interrupted.register()).rejects.toThrow("document was interrupted");
    expect(replaceState).not.toHaveBeenCalled();

    const remounted = new ParticipantClient({ baseUrl: "http://server.test/e/pilot" });
    await remounted.register();

    expect(remounted.hasCredential()).toBe(true);
    expect(replaceState).toHaveBeenCalledOnce();
  });

  it("swallows synchronous and asynchronous voice-diagnostic failures", async () => {
    const fetchMock = vi.spyOn(globalThis, "fetch")
      .mockResolvedValueOnce(participantResponse("one", "credential"))
      .mockRejectedValueOnce(new TypeError("offline"));
    const client = new ParticipantClient({ baseUrl: "http://server.test" });
    await client.register();
    const cyclic: Record<string, unknown> = {};
    cyclic.self = cyclic;

    expect(() => client.postVoiceDiagnostic("ROOM1", "cyclic", cyclic)).not.toThrow();
    expect(() => client.postVoiceDiagnostic("ROOM1", "offline")).not.toThrow();
    await Promise.resolve();
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });
});

describe("checkedJson", () => {
  it("accepts JSON, empty success, and no-content responses", async () => {
    await expect(checkedJson(new Response("false", { status: 200 }))).resolves.toBe(false);
    await expect(checkedJson(new Response(null, { status: 204 }))).resolves.toBeUndefined();
    await expect(checkedJson(new Response("", { status: 200 }))).resolves.toBeUndefined();
  });

  it("preserves server error text and supplies a status fallback", async () => {
    await expect(checkedJson(new Response("capacity reached", { status: 429 }))).rejects.toThrow("capacity reached");
    await expect(checkedJson(new Response("", { status: 503 }))).rejects.toThrow("503");
  });

  it("reports malformed success JSON with its HTTP status", async () => {
    await expect(checkedJson(new Response("not json", { status: 200 }))).rejects.toThrow("invalid JSON (200)");
  });

  it("propagates network rejection without rewriting its cause", async () => {
    const failure = new TypeError("network unavailable");
    await expect(checkedJson(Promise.reject(failure))).rejects.toBe(failure);
  });
});

describe("shared participant protocol fixtures", () => {
  it("enforces the simplified transition graph independently", () => {
    const waiting = { state: "waiting", public_session_id: "SESSION1", role: "A", presence: {} } as const;
    const active = { state: "active", public_session_id: "SESSION1", role: "A", view: {}, available_actions: null, presence: {}, idle_deadline_at: "2099-01-01T00:00:00Z" } as const;
    const paused = { ...active, state: "paused", reason: { type: "partner_reconnecting", deadline_at: "2030-01-01T00:00:00Z" } } as const;
    expect(reduceParticipantState(waiting, active)).toBe(active);
    expect(reduceParticipantState(active, paused)).toBe(paused);
    expect(reduceParticipantState(paused, active)).toBe(active);
    expect(() => reduceParticipantState(active, waiting)).toThrow("active->waiting");
    expect(() => reduceParticipantState({ state: "registered" }, { state: "registered" })).not.toThrow();
  });
  it("covers every client operation and server payload with the current public session identifier", () => {
    expect(fixtures.client_messages.map((message) => message.type)).toEqual([
      "ready",
      "action",
      "message",
      "heartbeat",
      "log"
    ]);
    const messages = fixtures.server_messages.map((message) => decodeServerMessage(message));
    expect(messages.map((message) => message.type)).toEqual([
      "participant_state",
      "participant_state",
      "participant_state",
      "participant_state",
      "transition",
      "transition",
      "transition",
      "message",
      "presence",
      "voice_status",
      "action_rejected",
      "error"
    ]);
    for (const message of messages) {
      expect(message).not.toHaveProperty("room_id");
      expect(message).not.toHaveProperty("participant_session_id");
    }
  });

  it("decodes the shared snapshots identically over HTTP and WebSocket", async () => {
    const fetch = vi.spyOn(globalThis, "fetch").mockResolvedValueOnce(participantResponse("one", "credential-1"));
    const client = new ParticipantClient({ baseUrl: "http://server.test" });
    await client.register();
    for (const message of fixtures.server_messages.filter((entry) => entry.type === "participant_state")) {
      fetch.mockResolvedValueOnce(Response.json({ participant_state: message.participant_state }));
      const decoded = decodeServerMessage(message);
      expect(decoded.type === "participant_state" && decoded.participant_state).toEqual(await client.getParticipantState());
    }
    const paused = fixtures.server_messages.find((entry) => entry.participant_state?.state === "paused")!;
    for (const reason of [{}, { type: "partner_reconnecting" }, { type: "unknown", deadline_at: "later" }]) {
      const invalid = { ...paused.participant_state, reason };
      fetch.mockResolvedValueOnce(Response.json({ participant_state: invalid }));
      await expect(client.getParticipantState()).rejects.toThrow();
      expect(() => decodeServerMessage({ ...paused, participant_state: invalid })).toThrow();
    }
  });

  it("rejects unknown variants and malformed fields instead of trusting a type assertion", () => {
    expect(() => decodeServerMessage({ protocol_version: 3, type: "future", public_session_id: "SESSION1" })).toThrow("unknown");
    expect(() => decodeServerMessage({ protocol_version: 3, type: "participant_state", participant_state: { state: "active", public_session_id: "SESSION1", role: "C" } })).toThrow("role");
    expect(() => decodeServerMessage({ protocol_version: 3, type: "transition", public_session_id: "SESSION1", submission_id: null, observation: {}, available_actions: null })).toThrow("view");
    expect(() => decodeServerMessage({ protocol_version: 3, type: "transition", public_session_id: "SESSION1", submission_id: "7", view: {}, available_actions: null })).toThrow("submission_id");
    expect(() => decodeServerMessage({ protocol_version: 3, type: "action_rejected", public_session_id: "SESSION1", code: "wrong_turn" })).toThrow("submission_id");
    expect(() => decodeServerMessage({ protocol_version: 2, type: "participant_state", participant_state: { state: "registered" } })).toThrow("envelope");
    expect(() => decodeServerMessage({ protocol_version: 1, type: "participant_state", participant_state: { state: "registered" } })).toThrow("envelope");
  });

  it("keeps an absent observation distinct from a null one and never exposes actions", () => {
    const transitions = fixtures.server_messages
      .filter((message) => message.type === "transition")
      .map((message) => decodeServerMessage(message));
    expect(transitions.map((message) => "observation" in message)).toEqual([true, false, true]);
    expect(transitions.map((message) => message.type === "transition" && message.observation)).toEqual([{ moved: 1 }, undefined, null]);
    expect(transitions.map((message) => message.type === "transition" && message.submission_id)).toEqual([7, null, null]);
    for (const message of transitions) {
      expect(message).not.toHaveProperty("action");
      expect(message).not.toHaveProperty("actor");
    }
  });

  it("numbers sent actions without exposing the number to the game payload", () => {
    const socket = { readyState: WebSocket.OPEN, send: vi.fn() } as unknown as WebSocket;
    const client = new ParticipantClient({ baseUrl: "http://server.test" });
    expect(client.sendAction(socket, { move: 1 }, 4)).toBe(true);
    expect(JSON.parse((socket.send as ReturnType<typeof vi.fn>).mock.calls[0][0])).toEqual({ type: "action", action: { move: 1 }, submission_id: 4 });
    expect(client.sendAction({ readyState: 3 } as WebSocket, { move: 1 }, 5)).toBe(false);
  });

  it("maps the shared voice-transcript message onto the public camel-case value", () => {
    const fixture = fixtures.server_messages.find((message) => message.type === "message");
    if (!fixture || fixture.type !== "message") throw new Error("missing message fixture");
    expect(playerMessage(fixture.message)).toEqual({
      id: "message-1",
      sender: "B",
      text: "Hello",
      input: "voice_transcript",
      createdAt: "2026-08-21T12:00:00Z"
    });
  });
});

describe("study document URLs", () => {
  it.each([
    ["https://study.test/e/game~experiment", "https://study.test/e/game~experiment/information/"],
    ["https://study.test/e/experiment/", "https://study.test/e/experiment/information/"],
    ["/e/experiment", "/e/experiment/information/"],
    ["", "/information/"]
  ])("uses the configured experiment root %s", (baseUrl, expected) => {
    const client = new ParticipantClient({ baseUrl });
    expect(client.informationPageUrl("participants")).toBe(expected + "participants/");
    expect(client.informationPageUrl("privacy")).toBe(expected + "privacy/");
    expect(client.informationPageUrl("imprint")).toBe(expected + "imprint/");
  });
});
