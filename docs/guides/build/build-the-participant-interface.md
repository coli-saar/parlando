# Build the participant interface

The participant interface is the part of a game that runs in the participant's browser. It is divided between Parlando and the game. Parlando's client library owns everything that is common to all experiments: entry and consent, the waiting room, the conversation, the microphone, the connection to the server, leaving, the final screen with any Prolific return, and replay in the dashboard. The game owns only its board and its controls. This guide describes that division and the interface between the two parts. [Chapter 3 of the tutorial](../../tutorial/3-build-the-interface.md) builds a complete example.

## The participant lifecycle

A participant who opens an experiment's URL passes through a sequence of screens. Parlando renders all of them except the game itself.

![The participant's path through an experiment: entry, consent, waiting room, game, and final screen, with the exits at each stage.](../../images/diagrams/participant-journey.svg)

1. **Entry.** The page shows the game's name and **Enter waiting room**. If the experiment has consent statements, they are shown here and must be accepted first. A participant who declines leaves without a record.
2. **Waiting room.** The participant waits for a partner. A countdown shows how long the seat stays open, and each seat shows whether it is connected. In a human–agent experiment, the game starts immediately.
3. **Game.** `ParticipantApp` calls your `renderGame` function. The conversation panel, the session status, and **Leave game** are rendered by Parlando.
4. **Final screen.** When the game completes, `ParticipantApp` calls `renderCompletion` with the completion. When a session ends for another reason, such as a partner leaving or a timeout, Parlando explains what happened. For Prolific participants, it shows the completion code and the link back to Prolific.

## The snapshot

`renderGame(snapshot)` receives a `GameSnapshot` whenever anything relevant to the player changes.

| Field | Type | Meaning |
| --- | --- | --- |
| `sessionId` | string | The session's public identifier |
| `role` | `"A"` or `"B"` | The player's role |
| `view` | object | The role's current view, in the JSON form of the declared view type |
| `transition` | `{id, observation?}` or `null` | The last transition that this role perceived. `observation` is present only when the rules reported one. `id` changes with every transition. |
| `availableActions` | array or `null` | A list of legal actions, if the game provides one |
| `interactionEnabled` | boolean | Whether the player can act now. It is false while the connection is being restored and during replay. |
| `recruitmentSource` | `"direct"`, `"prolific"`, `"local_preview"`, or `null` | How this participant was admitted. It is `null` during replay. |
| `act(action)` | function | Submits an action. The promise resolves to `{status: "accepted", observation?}`, `{status: "rejected", code}`, or `{status: "superseded"}`. |
| `log(text)` | function | Writes free text to the session's research log for this participant, for example which part of the instructions was opened. The partner never sees it. Returns `false` when the entry could not be sent. |

Apart from these, the snapshot deliberately contains nothing. It does not contain the state, the partner's view, the partner's actions, or connection details. The interface should treat the view as the only source of truth about the game. It should not maintain its own copy of the game state or predict the outcome of actions, because the rules on the server may reject them. `superseded` means that the action was not delivered or its connection was replaced, and that the next view is authoritative.

The `transition` changes identity with every perceived transition, even when two consecutive observations have the same content. Use `transition.id` as a React key or effect dependency to trigger an animation for each new observation.

## A minimal interface

```jsx
import React from "react";
import { createRoot } from "react-dom/client";
import { ParticipantApp } from "@coli-saar/parlando-client/react";

function Board({ view, transition, interactionEnabled, act }) {
  return (
    <section>
      <p>Charge {view.charge} / {view.target}</p>
      {transition?.observation && <p>Your partner added {transition.observation.ticks}.</p>}
      <button disabled={!interactionEnabled || !view.your_turn} onClick={() => act({ ticks: 1 })}>
        Add one tick
      </button>
    </section>
  );
}

createRoot(document.getElementById("root")).render(
  <ParticipantApp
    renderGame={(snapshot) => <Board {...snapshot} />}
    renderCompletion={(outcome) => <p>Activated at {outcome.activated_at} ticks.</p>}
  />
);
```

This is essentially the Beacon Relay starter that `parlando new` creates. The project's `client/` directory contains `index.html`, `main.jsx`, a stylesheet, and a `package.json` that depends on `@coli-saar/parlando-client`, React, and Vite. `parlando build` runs `npm install` and `vite build --base ./` in that directory and packages the result.

## Placing the conversation

`ParticipantApp` displays the conversation panel below the game by default. To put it elsewhere, set `communicationPlacement="game"` and render exactly one `CommunicationWidget` inside your game:

```jsx
import { CommunicationWidget, ParticipantApp } from "@coli-saar/parlando-client/react";

<ParticipantApp
  communicationPlacement="game"
  renderGame={(snapshot) => (
    <main className="game-layout">
      <Board {...snapshot} />
      <aside className="game-dialogue"><CommunicationWidget /></aside>
    </main>
  )}
/>
```

The widget adapts to the experiment's communication mode. In typed chat it shows the message history and a text field. In speech it shows the microphone level, the microphone status, and the mute button. The same build therefore serves both conditions.

The live conversation panel shows up to 50 messages received by the current page. A reconnection keeps the messages already displayed, and a page reload starts with an empty panel. If the players must be able to refer back to earlier information after a reload, that information belongs in the view.

## Replay

The dashboard's replay renders recorded sessions with your interface code. It passes the same kind of snapshot to `renderGame`, with `interactionEnabled` set to `false` and `recruitmentSource` set to `null`. A `CommunicationWidget` placed inside the game shows the conversation up to the selected moment. If the interface disables its controls when `interactionEnabled` is false, replay works without further effort.

## Other exports

The React entry point also exports `MicrophoneLevelMeter`, `MicrophoneMuteButton`, and `TranscriptionProgress` for interfaces that arrange the speech controls themselves, `PartnerReconnectNotice`, `ProlificHandoff`, and `ReplayPlayer`. The package root exports `ParticipantClient`, a lower-level client for interfaces that do not use React. See the [participant client library reference](../../reference/participant-client.md) and the [participant client protocol](../../reference/participant-client-protocol.md).

## Packaging constraints

The built interface must have an `index.html` at its root and refer to its assets with relative URLs. The paths `api`, `ws`, `admin`, and `health` are reserved for the host. Include only the files the browser needs. Do not put credentials or provider keys in the interface. Speech recognition and synthesis are configured on the server, and the interface receives only status information about them.

## Next steps

- [Style the participant interface](style-the-participant-interface.md)
- [Test a game](test-a-game.md)
