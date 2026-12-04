# Write an agent

An agent is a program that occupies one role in a session. It is bound by the same rules and the same information boundary as a human participant: it receives its role's views, its role's observations, and the other player's messages, and it submits actions and messages of the same form that the participant interface submits. It never receives the authoritative game state, the other role's view, or the actions themselves. A study can therefore replace one participant by an agent without changing the game, and the resulting sessions are recorded and exported in the same format as human–human sessions.

This guide describes the life cycle that every agent follows and the two ways of implementing one: as a **remote agent**, a separate Python process that the host contacts over gRPC, or as a **local agent**, a WebAssembly component written in Rust that runs inside the host. [Chapter 6 of the tutorial](../../tutorial/6-add-a-practice-partner.md) builds a remote agent for Pantry step by step; the examples here use the same game.

## The life cycle of an agent

Parlando creates a new agent for every session and discards it when the session ends, so agents of concurrent sessions never share state. Within a session, Parlando calls the agent's callbacks in a fixed order:

1. **Construction.** The factory receives a context with the agent's role, a seed, and the settings from the experiment configuration. It returns the agent. Expensive preparation, such as loading a model, belongs here: Parlando delivers the first view only after construction has finished.
2. **`start(view)`** delivers the role's initial view.
3. **`observe(delivery)`** delivers what the agent perceives after the session has changed. A delivery contains a **transition**, a **message**, or both. A transition consists of the role's observation of an accepted action, if the game produced one, and the role's complete view after that action. A message is a text from the other player; in speech experiments, it is the final transcript of an utterance.
4. **`decide(reason)`** gives the agent an opportunity to act. It returns a **decision**, which may contain an action, a message, a request to be woken up later, or nothing. The `reason` states why Parlando is asking.
5. **`finish(completion)`** delivers the game's completion when the session has ended.
6. **`shutdown()`** lets the agent release resources.

Steps 3 and 4 repeat until the game completes or the session ends for another reason.

An agent receives a transition after each of its own accepted actions, and after the partner's accepted actions only when the game gives the agent's role an observation or changes its view. A partner action that does neither is invisible, exactly as it is to a human in that role. A delivery's transition carries an `own_action` flag that distinguishes the confirmation of the agent's own action from a perceived partner action.

### Decision opportunities

The agent does not run continuously. In a session with a human participant, Parlando calls `decide` when the session starts, after each delivery, after one of the agent's actions has been rejected, and when a wakeup that the agent requested falls due. Deliveries that arrive while the agent is busy are queued and observed before the next call to `decide`. An agent that wants to act after a period of silence, for example to prompt a hesitant participant, must request a wakeup; [Control when an agent acts](control-when-an-agent-acts.md) describes this. In agent–agent runs, an explicit schedule determines which agent is asked next; see [Evaluate agents without participants](evaluate-agents-without-participants.md).

The possible reasons are:

| Reason | Meaning |
| --- | --- |
| `session_started` | The session has started and the initial view has been delivered. |
| `after_observation` | A transition or message has been delivered. |
| `wakeup_due` | A wakeup requested by the agent has fallen due. |
| `action_rejected` | The agent's last action was rejected. The game's rejection code is attached. |
| `scheduled` | An agent–agent run's schedule has selected this agent. |

### Actions, messages, and rejections

The rules validate every action an agent proposes, as they do for a human. A rejected action does not change the state. Parlando asks the agent to decide again with the reason `action_rejected` and the game's rejection code. Each experiment sets an **invalid-action limit** (three by default): when an agent's actions are rejected that many times in one session, Parlando records an agent error and stops calling the agent. The session itself is not ended at that point: it remains open until the participant leaves or the idle timeout ends it. (The dashboard's help text for this setting says that the session ends; in the current version, it does not.)

A decision that contains both an action and a message sends the message only if the action is accepted. This allows an agent to accompany a move with a comment, such as "Okay, the blue tin goes in slot 1", without the comment appearing when the move fails.

In a human–agent session, Parlando waits for each callback without a time limit. A callback that raises an error is recorded as an agent error, and Parlando stops calling the agent for the rest of the session, which then ends when the participant leaves or by the idle timeout. Errors in `observe` count toward the invalid-action limit instead.

## Remote agents in Python

A remote agent is a Python program built with the Parlando agent SDK, which is installed as `parlando-remote-agent` and imported as `parlando_agent_sdk`. The program runs a gRPC server; the host connects to it when a session needs an agent. Because the agent is an ordinary Python process, it can use any library and call any service, including language models.

```sh
python3 -m venv agent-env
agent-env/bin/python -m pip install parlando-remote-agent==0.8.0
```

An agent subclasses `Agent` and overrides the callbacks it needs. The default `observe` method splits a delivery into `observe_transition(observation, view)` and `observe_message(sender, text)`, so most agents override these two instead. Views, observations, actions, and completions are the JSON values that the game's declarations define, represented as Python dictionaries, lists, strings, and numbers.

The following agent is the core of the practice Builder from the tutorial ([`games/pantry/agent/practice_builder.py`](../../../games/pantry/agent/practice_builder.py)):

```python
from parlando_agent_sdk import Agent, Context, Decision, serve

class PracticeBuilder(Agent):
    def __init__(self, context: Context) -> None:
        self.log = context.logger.log
        self.view = {}
        self.pending = None

    async def start(self, view):
        self.view = view
        self.pending = Decision(message="Hi! I'm ready. Tell me which item goes in which slot.")

    async def observe_transition(self, observation, view):
        self.view = view

    async def observe_message(self, sender, text):
        self.pending = self.interpret(text.lower())  # a move, a question, or nothing

    async def decide(self, reason):
        decision, self.pending = self.pending, None
        if reason.kind == "action_rejected":
            return Decision(message=f"Sorry, I couldn't do that ({reason.rejection_code}).")
        return decision or Decision()


def create_agent(context: Context) -> PracticeBuilder:
    return PracticeBuilder(context)


if __name__ == "__main__":
    serve(create_agent, host="127.0.0.1", port=50051)
```

`serve` takes a factory, calls it once per session with that session's `Context`, and serves the agents on the given address. The context provides:

| Field | Content |
| --- | --- |
| `role` | `"A"` or `"B"` |
| `seed` | An integer for the agent's own randomness. It is recorded with the session, so that a seeded agent can be rerun. |
| `settings` | The mapping entered as **Remote configuration** in the experiment, parsed from YAML |
| `logger` | `logger.log(text)` writes a line to the session log, which the dashboard shows under **Game/agent logs** |
| `checkpoint_id` | The model checkpoint, in reinforcement-learning runs; otherwise `None` |

Passing an `Agent` subclass to `serve` instead of a factory function also works, but the class is then constructed without arguments and cannot read the context.

When the game reports no observation for a transition, `observe_transition` receives the sentinel `NO_OBSERVATION`. It is distinct from `None`, which is the value of a game whose observation type is the unit type. Test for it with `observation is NO_OBSERVATION`.

To distinguish the confirmation of the agent's own action from a partner action, override `observe(delivery)` and read `delivery.transition.own_action`.

### Connecting the host to the agent

Start the agent before the session begins and leave it running. In the experiment configuration, set **Participant pairing** to **Human vs agent**, select **Remote gRPC agent**, and enter the agent's address as **Agent endpoint**. Any mapping entered as **Remote configuration** reaches the agent as `context.settings`; it is a convenient place for the model name, a prompt variant, or another condition variable, because it is recorded with every session. [Pair participants with an agent](../run/pair-participants-with-an-agent.md) describes the configuration in full, including the network settings needed when the agent runs on a different machine than the host.

A single agent process serves all sessions of an experiment; by default it accepts up to 128 concurrent agents.

## Local agents in Rust

A local agent is compiled to a WebAssembly component and installed on the host next to the game. It runs inside the host process, requires no separate service, and is subject to the same isolation as the game. Its callbacks must return immediately, so a local agent cannot perform network requests; agents that call external services must be remote agents.

`parlando agent new` creates a Rust project for a local agent from a built game package. The game may be written in either language:

```sh
parlando agent new pantry.literal_builder --game pantry/dist/pantry-0.1.0.zip --name "Literal Builder"
cd pantry.literal_builder
```

The project contains `agent.yaml`, which records the game package and its SHA-256 digest; `src/game.rs`, which contains Rust types generated from the game's declarations; and `src/lib.rs`, which contains the policy. The generated policy plays role A and does nothing. A Builder must use the role-B types:

```rust
type View = game::ViewB;
type Observation = game::ObservationB;
```

The policy implements the `Agent` trait, whose callbacks correspond to the Python ones: `init` (construction), `start`, `observe`, `respond` (decide), `finish`, and `shutdown`. The following policy follows explicit instructions and asks a question otherwise:

```rust
struct Policy {
    view: Option<game::ViewB>,
    pending: Option<Response<game::Action>>,
}

#[async_trait]
impl Agent for Policy {
    // Config, Action, View, Observation, Completion, and definition() as generated

    async fn init(_context: InitContext<Self::Config>) -> Result<Self> {
        Ok(Self { view: None, pending: None })
    }

    async fn start(&mut self, view: Self::View) -> Result<()> {
        self.view = Some(view);
        Ok(())
    }

    async fn observe(&mut self, event: Delivery<Self::Observation, Self::View>) -> Result<()> {
        if let Some(transition) = event.transition {
            self.view = Some(transition.view);
        }
        if let (Some(message), Some(view)) = (event.message, &self.view) {
            self.pending = Some(interpret(&message.text, &view.items));
        }
        Ok(())
    }

    async fn respond(&mut self, reason: RespondReason) -> Result<Response<Self::Action>> {
        if let RespondReason::ActionRejected(code) = reason {
            return Ok(Response::message(format!("Sorry, I couldn't do that ({code}).")));
        }
        Ok(self.pending.take().unwrap_or_default())
    }
}
```

The function `interpret` returns `Response::action_and_message(game::Action::Place { item, slot }, ...)` when the message names exactly one slot and one item, and `Response::message(...)` with a question otherwise. `Response::default()` does nothing.

Build the agent package and check it against the game:

```sh
parlando build
```

The command writes `dist/agent-pantry.literal_builder-0.1.0.zip`. Install it on the host after the game, as described in [Install games and agents on a host](../run/install-games-and-agents.md). It then appears in the experiment configuration as an option of **Agent**, under its display name.

When the game changes, build the new game package and pin it in the agent project before rebuilding the agent:

```sh
parlando agent set-game ../pantry/dist/pantry-0.2.0.zip
parlando build
```

`set-game` records the new package's version and digest and regenerates `src/game.rs`. If the game's declarations changed, the compiler reports where the policy must be adapted.

### Settings for local agents

A local agent declares its settings as a Rust type, `Config`, and lists the corresponding form fields in the `config_fields` of its `definition()`. The dashboard shows these fields when the agent is selected, and Parlando validates the values before a session starts. Each automated participant's settings are recorded as a fingerprint, so that sessions with different settings can be distinguished in the export.

## Choosing between remote and local agents

| | Remote agent (Python) | Local agent (Rust) |
| --- | --- | --- |
| Runs | In its own process, anywhere the host can reach | Inside the host |
| Can call external services | Yes | No |
| Must be running before sessions start | Yes | No; installed once like a game |
| Typed game declarations | No; works with JSON values | Yes; generated from the game |
| Typical use | Language models, learned policies, prototypes | Scripted baselines and practice partners that must always be available |

Both kinds of agents can be used in human–agent experiments and in agent–agent runs.

## Testing an agent

Before pairing participants with an agent, play against it yourself in a local preview, as described in [chapter 6 of the tutorial](../../tutorial/6-add-a-practice-partner.md). For systematic tests, let it play against a scripted partner in an agent–agent run, which plays many sessions in seconds and records every decision: see [Evaluate agents without participants](evaluate-agents-without-participants.md).
