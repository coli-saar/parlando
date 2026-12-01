import { describe, expect, it } from "vitest";
import type { ReactElement, ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ParticipantApp, type GameSnapshot } from "@coli-saar/parlando-client/react";
import { App } from "./App";
import type { GameAction, StationObservation, StationView } from "./game/types";

/** Renders the game through the same callback the participant shell calls. */
function render(snapshot: GameSnapshot<StationView, GameAction, StationObservation>): string {
  const element = App() as ReactElement<{ children: ReactElement }>;
  const gate = element.props.children as ReactElement<{
    renderGame: (snapshot: GameSnapshot<StationView, GameAction, StationObservation>) => ReactNode;
  }>;
  return renderToStaticMarkup(<>{gate.props.renderGame(snapshot)}</>);
}

/** A role-private view of the opening station. */
const view: StationView = {
  actions: [],
  players: {
    A: { room: "power", position: { x: 2, y: 2 }, plateHeld: false },
    B: { room: "valve", position: { x: 9, y: 6 }, plateHeld: false }
  },
  fuses: { blue: false, yellow: false, red: false },
  breakers: { main: false, aux: false },
  valves: { A: false, C: false, floodgate: false },
  overrideHeld: false,
  battery: { location: "charger", charged: false, spent: false },
  relay: "bypass",
  pressureDrained: false,
  oxygenFanTripped: false,
  knowledge: { A: [], B: [] },
  beaconLaunched: false,
  role: "A",
  systems: {
    pumpPowered: false,
    chargerFed: false,
    coolingRestored: false,
    oxygenStable: false,
    powerStable: false,
    doorAccess: false,
    signalRouted: false,
    batteryReady: false,
    readyToLaunch: false
  },
  privateKnowledge: []
};

/** A snapshot of `view` whose last perceived transition carried `effects`, or none at all. */
function snapshot(effects: string[] | null): GameSnapshot<StationView, GameAction, StationObservation> {
  return {
    sessionId: "test",
    role: "A",
    recruitmentSource: null,
    view,
    transition: effects ? { id: 1, observation: { effects } } : null,
    availableActions: null,
    interactionEnabled: true,
    act: async () => ({ status: "superseded" })
  };
}

describe("Space Game startup", () => {
  it("delegates Parlando setup and waiting-room startup to the SDK gate", () => {
    const element = App() as ReactElement<{ children: ReactElement }>;
    const gate = element.props.children as ReactElement<{
      renderGame: unknown;
    }>;

    expect(element.type).toBe("main");
    expect(gate.type).toBe(ParticipantApp);
    expect(typeof gate.props.renderGame).toBe("function");
  });
});

describe("Space Game effects", () => {
  it("flashes the devices and rooms named by the transition's observation", () => {
    const html = render(snapshot(["device:fuse-blue", "room:power"]));
    expect(html).toContain("effect-flash");
    expect(html).toMatch(/device-fuse-blue[^"]* effect-flash/);
  });

  it("flashes nothing for a view without an observed transition", () => {
    expect(render(snapshot(null))).not.toContain("effect-flash");
    expect(render(snapshot([]))).not.toContain("effect-flash");
  });
});
