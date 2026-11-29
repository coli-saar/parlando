import { ParticipantApp } from "@coli-saar/parlando-client/react";
import { Ending } from "./Ending";
import { GameView } from "./GameView";
import type { Action, Completion, Observation, View } from "./game";

/** Provides the scene and the ending inside Parlando's participant lifecycle. */
export function App() {
  return (
    <ParticipantApp<View, Action, Completion, Observation>
      renderGame={(snapshot) => <GameView snapshot={snapshot} />}
      renderCompletion={(completion) => <Ending completion={completion} />}
    />
  );
}
