# 6. Add a practice partner

Playing both roles yourself tests the interface, but it is slow, and it does not show how the game behaves with a partner whose responses you do not control. This chapter writes a simple agent that plays the Builder, so that you can pilot the Director's side alone. The agent is also a first example of the agent interface, which [Write an agent](../guides/agents/write-an-agent.md) treats in full.

## What the agent does

The practice Builder reads the Director's messages and turns each one into at most one move or one question. It understands instructions of the form "put the blue tin in slot 1", "clear slot 2", and "done". When an instruction names a color but not a kind, or a kind but not a color, it asks which item is meant. This makes it a useful foil for the Director's side of the game: it behaves like a cooperative but literal partner, and it produces clarification requests of the kind the game is designed to elicit.

The agent is a **remote agent**: a separate Python program that the host contacts over the network with gRPC. Parlando delivers to it exactly what a human Builder would receive, which is the Builder's views and the Director's messages, and it sends back actions and messages.

## Install the agent SDK

Create a separate Python environment for the agent and install the Parlando remote agent SDK:

```sh
python3 -m venv agent-env
agent-env/bin/python -m pip install parlando-remote-agent==0.8.0
```

The package is installed as `parlando-remote-agent` and imported as `parlando_agent_sdk`.

## Write the agent

Save the following as `agent/practice_builder.py` in the game project. The complete file, with a few more instruction patterns, is [`games/pantry/agent/practice_builder.py`](../../games/pantry/agent/practice_builder.py).

```python
import re

from parlando_agent_sdk import Agent, Context, Decision, serve

COLORS = ("red", "blue", "green")
KINDS = ("jar", "tin")


class PracticeBuilder(Agent):
    """Turns each Director message into at most one shelf move or one question."""

    def __init__(self, context: Context) -> None:
        self.log = context.logger.log
        self.view = {}
        self.pending = None  # the next Decision to return
        self.last_slot = None  # lets "the jar" answer a question about the same slot
        self.partial = ([], [])  # colors and kinds named in an instruction we asked about

    async def start(self, view):
        self.view = view
        self.pending = Decision(message="Hi! I'm ready. Tell me which item goes in which slot.")

    async def observe_transition(self, observation, view):
        self.view = view

    async def observe_message(self, sender, text):
        self.pending = self.interpret(text.lower())
        self.log(f"instruction {text!r} -> {self.pending}")

    async def decide(self, reason):
        decision, self.pending = self.pending, None
        if reason.kind == "action_rejected":
            return Decision(message=f"Sorry, I couldn't do that ({reason.rejection_code.replace('_', ' ')}).")
        return decision or Decision()
```

The class overrides four callbacks of `Agent`. Parlando calls them in a fixed order for each session.

- `start(view)` receives the Builder's first view. The agent prepares a greeting.
- `observe_transition(observation, view)` is called after each accepted action that changes the Builder's view. The agent keeps the latest view.
- `observe_message(sender, text)` receives each message from the Director. The agent interprets it and stores the resulting decision.
- `decide(reason)` is Parlando asking the agent whether it wants to act. It is called after the session starts, after each delivery, and after one of the agent's actions has been rejected. The agent returns a `Decision`, which can contain an `action`, a `message`, or both. An empty `Decision()` means that the agent does nothing for now.

The constructor receives a `Context` with the agent's role, the session's seed, the settings from the experiment configuration, and a logger. Lines written to the logger are stored with the session and appear in the dashboard when **Game/agent logs** is selected.

The interpretation is ordinary Python. It finds a slot number and an item in the instruction, and asks a question when the item is underspecified:

```python
    def interpret(self, text: str) -> Decision:
        if re.search(r"\b(done|finished|that's it)\b", text):
            return Decision(action={"type": "finish"}, message="Okay, I'm finishing the shelf.")
        slot = self.slot(text) or self.last_slot
        self.last_slot = slot
        if slot is None:
            return Decision(message="Which slot do you mean? Please give a number.")
        if re.search(r"\b(clear|empty|remove)\b", text):
            return Decision(action={"type": "clear", "slot": slot - 1}, message=f"Cleared slot {slot}.")
        colors = [c for c in COLORS if c in text] or self.partial[0]
        kinds = [k for k in KINDS if re.search(rf"\b{k}s?\b", text)] or self.partial[1]
        self.partial = ([], [])
        if len(colors) == 1 and len(kinds) == 1:
            item = f"{colors[0]} {kinds[0]}"
            return Decision(action={"type": "place", "item": item, "slot": slot - 1},
                            message=f"Okay, the {item} goes in slot {slot}.")
        self.partial = (colors, kinds)
        if len(colors) == 1:
            return Decision(message=f"Do you mean the {colors[0]} jar or the {colors[0]} tin?")
        if len(kinds) == 1:
            return Decision(message=f"Which {kinds[0]}: red, blue or green?")
        return Decision(message="Which item should go there?")
```

The actions have the same JSON form as the actions that the Builder's interface submits. A `Decision` that contains both an action and a message sends the message only if the action is accepted.

When the agent has asked a question, it remembers the color or kind that the instruction named, so that a short answer such as "the jar" completes the earlier instruction.

The script ends with a factory function and starts the gRPC server:

```python
def create_agent(context: Context) -> PracticeBuilder:
    """Create one agent per session. Parlando calls this when a session starts."""
    return PracticeBuilder(context)


if __name__ == "__main__":
    serve(create_agent, host="127.0.0.1", port=50051)
```

`serve` calls the factory for every session that the host starts, so concurrent sessions do not share state. The factory receives the session's `Context`. You can also pass an `Agent` subclass to `serve` directly, but it is then constructed without arguments and has no access to the context.

## Run the agent

Start the agent in its own terminal and leave it running:

```sh
agent-env/bin/python agent/practice_builder.py
```

## Configure a human–agent experiment

In the Pantry dashboard, create a new experiment called `pantry-agent`. In its **Configuration**:

1. Under **Game configuration**, enter `slots: 3`.
2. Under **Players and agents**, set **Participant pairing** to **Human vs agent**. Parlando shows the agent settings. **Agent** offers **Remote gRPC agent**, together with any local agents installed for this game.
3. Enter `http://127.0.0.1:50051` as **Agent endpoint**.
4. Choose **Save new revision**.

![The Players and agents section configured for a human–agent experiment with the remote gRPC agent at http://127.0.0.1:50051.](../images/screenshots/configuration-players-agent.png)

In a human–agent experiment, the agent always takes role B, so the participant is the Director. **Invalid-action limit** ends the session if the agent proposes too many illegal actions.

## Play against the agent

Start a local preview of `pantry-agent` and open its participant URL in one browser window. After **Enter waiting room**, the game starts immediately, because the agent is always available. Give instructions in the chat and watch the shelf change.

![The Director's screen in a session with the practice Builder. The agent asked whether "the blue one" meant the jar or the tin and then confirmed each move in the chat.](../images/screenshots/agent-director-chat.png)

In the dashboard, the agent appears in the session overview as a participant of kind agent, and its log lines appear in the session log under **Game/agent logs**.

## Next

[7. Collect and analyze sessions](7-collect-and-analyze.md)
