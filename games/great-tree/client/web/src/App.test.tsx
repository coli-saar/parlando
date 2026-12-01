import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ActiveGreatTree, GreatTreeSuccess } from "./App";
import { ALL_LIMB_IDS, ALL_ROOT_IDS } from "./game/types";
import type { GreatTreeView } from "./game/types";

/** Creates the subset of participant state consumed by the game view. */
function makeSnapshot(overrides: {
  view: GreatTreeView;
  interactionEnabled?: boolean;
}) {
  return {
    view: overrides.view,
    interactionEnabled: overrides.interactionEnabled ?? true,
    act: vi.fn().mockResolvedValue({ status: "accepted" })
  };
}

describe("ActiveGreatTree", () => {
  it("renders CrownView when the view role is crown", () => {
    const snapshot = makeSnapshot({
      view: { role: "crown", limbs: ALL_LIMB_IDS.map((id) => ({ id, sun: false, water: false })) }
    });
    render(<ActiveGreatTree snapshot={snapshot} />);
    expect(screen.getByRole("img", { name: /crown/i })).toBeInTheDocument();
  });

  it("renders RootView when the view role is root", () => {
    const snapshot = makeSnapshot({
      view: { role: "root", roots: ALL_ROOT_IDS.map((id) => ({ id, thawed: false, running: false })) }
    });
    render(<ActiveGreatTree snapshot={snapshot} />);
    expect(screen.getByRole("img", { name: /roots/i })).toBeInTheDocument();
  });

  it("submits a move through the promise-returning act and renders only the view", () => {
    const snapshot = makeSnapshot({
      view: { role: "crown", limbs: ALL_LIMB_IDS.map((id) => ({ id, sun: false, water: false })) }
    });
    render(<ActiveGreatTree snapshot={snapshot} />);
    fireEvent.click(screen.getAllByRole("button", { name: "gate" })[0]);
    expect(snapshot.act).toHaveBeenCalledTimes(1);
    expect(snapshot.act.mock.calls[0][0]).toMatchObject({ type: "setSun", lit: true });
  });

  it("keeps replay gates visible and disables pointer and keyboard actions", () => {
    const snapshot = makeSnapshot({
      view: { role: "crown", limbs: ALL_LIMB_IDS.map((id) => ({ id, sun: false, water: false })) },
      interactionEnabled: false
    });
    render(<ActiveGreatTree snapshot={snapshot} />);
    for (const gate of screen.getAllByRole("button", { name: "gate" })) {
      expect(gate).toHaveAttribute("aria-disabled", "true");
      fireEvent.click(gate);
      fireEvent.keyDown(gate, { key: "Enter" });
    }
    expect(snapshot.act).not.toHaveBeenCalled();
  });

  it("describes normal completion as a cooperative success", () => {
    render(<GreatTreeSuccess completion={{ floweredLimbs: ["spire", "hook", "fork"] }} />);
    expect(screen.getByText("Success")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "The Great Tree is in bloom!" })).toBeInTheDocument();
    expect(screen.getByText("3 of five limbs flowered together.")).toBeInTheDocument();
  });
});
