/**
 * The participant's whole game surface: a row of chamber dots and the chamber scene.
 *
 * It renders one `GameSnapshot`: the `view` is what the player perceives now and the transition
 * carries what they perceived of the last accepted action. It relies on the framework for `interactionEnabled` (false while
 * waiting or disconnected) and on the server for the list of legal actions. The game carries no
 * text: everything a player needs to understand, act and see the outcome is in the picture, and
 * players talk to each other through the SDK's communication widget.
 */
import type { GameSnapshot } from "@coli-saar/parlando-client/react";
import { Scene } from "./Scene";
import type { Action, Observation, View } from "./game";

/** Three dots showing how far up the tower the pair has climbed; lit up to the current chamber. */
function ChamberDots({ chamber }: { chamber: number }) {
  return (
    <div className="dots" role="img" aria-label={`Chamber ${chamber} of 3`}>
      {[1, 2, 3].map((n) => <span key={n} className={n <= chamber ? "lit" : ""} />)}
    </div>
  );
}

/** Renders one chamber for the current role. A new chamber remounts the scene so it starts fresh. */
export function GameView({ snapshot }: { snapshot: GameSnapshot<View, Action, Observation> }) {
  const { view, transition, interactionEnabled, act } = snapshot;
  return (
    <main className="tower">
      <ChamberDots chamber={view.chamber} />
      <Scene key={view.chamber} view={view} transition={transition} enabled={interactionEnabled} act={act} />
    </main>
  );
}
