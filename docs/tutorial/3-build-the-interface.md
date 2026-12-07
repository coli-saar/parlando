# 3. Build the participant interface

The participant interface is the web application that each player sees. Parlando's client library supplies the frame around the game: the entry page, consent, the waiting room, the conversation panel, the connection status, and the final screen. Your code renders only the game itself, from the view of the player's role, and submits that player's actions. This chapter writes Pantry's interface in React.

## How the interface receives the game

The client library's `ParticipantApp` component connects to the host, takes the participant through entry and pairing, and then calls your `renderGame` function with a **snapshot** every time the player's situation changes. The snapshot contains everything the interface needs:

| Field | Meaning |
| --- | --- |
| `role` | `"A"` or `"B"` |
| `view` | The role's current view, as returned by `view_a` or `view_b` |
| `transition` | The role's most recent observation, as `transition.observation`, or `null` |
| `interactionEnabled` | Whether the player can act now. It is false while reconnecting and during replay. |
| `act(action)` | Submits an action and returns a promise of the result: `{status: "accepted"}`, `{status: "rejected", code}`, or `{status: "superseded"}` |

The interface never computes the game's outcome itself. It displays the view, sends actions, and waits for the next snapshot. The rules on the server decide what happened.

## Render the two roles

Pantry's interface has one component per role. Both share a small component that draws an item. The complete file is [`games/pantry/client/main.jsx`](../../games/pantry/client/main.jsx).

```jsx
import React, { useState } from "react";
import { createRoot } from "react-dom/client";
import { CommunicationWidget, ParticipantApp } from "@coli-saar/parlando-client/react";

/** Draws one item as a jar or a tin in its color, with its name underneath. */
function Item({ name }) {
  if (!name) return <span className="item item-empty">empty</span>;
  const [color, kind] = name.split(" ");
  return (
    <span className={`item item-${kind}`} style={{ "--item": `var(--${color})` }}>
      <span className="item-shape" aria-hidden="true" />
      <span className="item-name">{name}</span>
    </span>
  );
}
```

The Director's component displays the target and the move count from the view. It reads the observation from `transition` to highlight the slot that the Builder changed most recently. The status line is based on the view rather than the observation, because the view is restored when a participant reloads the page and the observation is not:

```jsx
function Director({ view, transition }) {
  const changed = transition?.observation?.slot;
  return (
    <section aria-labelledby="pantry-title">
      <h1 id="pantry-title">Pantry</h1>
      <p>You are the <strong>Director</strong>. Your partner cannot see this target shelf. Tell them where each item goes.</p>
      <ol className="shelf">
        {view.target.map((item, slot) => (
          <li key={slot} className={slot === changed ? "slot slot-changed" : "slot"}>
            <span className="slot-number">Slot {slot + 1}</span>
            <Item name={item} />
          </li>
        ))}
      </ol>
      <p role="status">
        {view.builder_moves === 0
          ? "Your partner has not changed the shelf yet."
          : `Your partner has made ${view.builder_moves} ${view.builder_moves === 1 ? "move" : "moves"}.`}
        {changed !== undefined && ` The last one changed slot ${changed + 1}.`}
      </p>
    </section>
  );
}
```

The Builder's component lets the player select an item and then a slot. Each click submits an action through `act`. If the rules reject the action, the component shows the rejection code. It does not try to anticipate the rules: the server is the only authority on what is legal.

```jsx
function Builder({ view, interactionEnabled, act }) {
  const [selected, setSelected] = useState(null);
  const [problem, setProblem] = useState(null);
  const submit = async (action) => {
    const result = await act(action);
    setProblem(result.status === "rejected" ? result.code.replaceAll("_", " ") : null);
    if (result.status === "accepted") setSelected(null);
  };
  return (
    <section aria-labelledby="pantry-title">
      <h1 id="pantry-title">Pantry</h1>
      <p>You are the <strong>Builder</strong>. Your partner knows how the shelf should look. Choose an item, then a slot.</p>
      <div className="pool" role="group" aria-label="Items">
        {view.items.map((item) => (
          <button key={item} className="pool-item" aria-pressed={selected === item}
            disabled={!interactionEnabled} onClick={() => setSelected(item)}>
            <Item name={item} />
          </button>
        ))}
      </div>
      <ol className="shelf">
        {view.shelf.map((item, slot) => (
          <li key={slot} className="slot">
            <span className="slot-number">Slot {slot + 1}</span>
            <button className="slot-target" disabled={!interactionEnabled || !selected}
              onClick={() => submit({ type: "place", item: selected, slot })}
              aria-label={`Place ${selected ?? "an item"} in slot ${slot + 1}`}>
              <Item name={item} />
            </button>
            <button className="slot-clear" disabled={!interactionEnabled || !item}
              onClick={() => submit({ type: "clear", slot })}>Clear</button>
          </li>
        ))}
      </ol>
      <button className="finish" disabled={!interactionEnabled || view.shelf.includes(null)}
        onClick={() => submit({ type: "finish" })}>The shelf is finished</button>
      {problem && <p className="problem" role="alert">That move was not possible: {problem}.</p>}
    </section>
  );
}
```

The actions are plain JavaScript objects in the JSON form of the action types declared in [chapter 2](2-write-the-rules.md). The `type` property selects the variant.

## Place the conversation beside the board

By default, `ParticipantApp` displays the conversation panel below the game. In Pantry, the players look back and forth between the board and the conversation constantly, so the panel belongs beside the board. Setting `communicationPlacement="game"` tells `ParticipantApp` not to render the panel itself. Your layout then renders a `CommunicationWidget` wherever it should appear:

```jsx
function Layout({ snapshot }) {
  return (
    <div className="pantry-layout">
      {snapshot.role === "A" ? <Director {...snapshot} /> : <Builder {...snapshot} />}
      <aside className="pantry-dialogue" aria-label="Conversation with your partner">
        <CommunicationWidget />
      </aside>
    </div>
  );
}

createRoot(document.getElementById("root")).render(
  <ParticipantApp
    communicationPlacement="game"
    renderGame={(snapshot) => <Layout snapshot={snapshot} />}
    renderCompletion={(outcome) => (
      <p>The shelf is finished: {outcome.correct} of {outcome.slots} slots are correct, after {outcome.moves} moves.</p>
    )}
  />
);
```

`CommunicationWidget` adapts to the experiment's communication mode. In typed chat it shows the message history and a text field. In speech it shows the microphone level, the connection status, and a mute button. The interface code is the same for both. `renderCompletion` receives the completion from the rules and renders the game-specific part of the final screen.

## Style the game

The starter's stylesheet, renamed to `client/pantry.css`, styles both Parlando's screens and the game. Pantry adds rules for the shelf and the items and places the board and the conversation in a two-column grid. See [`games/pantry/client/pantry.css`](../../games/pantry/client/pantry.css) and [Style the participant interface](../guides/build/style-the-participant-interface.md). Rename the stylesheet reference and the page title in `client/index.html` as well.

![The Builder's screen during a game. The item pool is above the shelf, the first two slots are filled, and the conversation runs in the panel on the right.](../images/screenshots/pantry-builder-midgame.png)

## Next

[4. Test the game](4-test-the-game.md)
