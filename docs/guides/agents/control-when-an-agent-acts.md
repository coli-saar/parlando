# Control when an agent acts

A human player can act at any moment, and so can an agent in a session with a human: an agent's actions and messages are not restricted to turns unless the game's rules impose turns. What Parlando controls is when it *asks* the agent. This guide describes when an agent is given the opportunity to decide, how an agent can create further opportunities with wakeups, and how agent–agent runs replace these opportunities by an explicit schedule.

## Decision opportunities with a human partner

In a human–agent session, Parlando calls the agent's `decide` method in four situations:

- when the session starts (`session_started`),
- after each delivery of a transition or message (`after_observation`),
- after an action of the agent has been rejected (`action_rejected`), and
- when a wakeup requested by the agent falls due (`wakeup_due`).

Deliveries are queued while the agent is busy, and the agent observes all queued deliveries before it decides again. An agent therefore always decides on the latest state it can perceive, but it is not asked once per delivery: if the participant sends three messages while the agent is still deciding, the agent observes all three and then decides once.

An agent that returns an empty decision does nothing and is not asked again until one of the four situations occurs. This is the appropriate behavior for an agent that responds to its partner, such as the practice Builder in the [tutorial](../../tutorial/README.md). An agent that should take the initiative, for example by prompting a participant who has been silent, or by pacing its own moves to resemble human timing, uses a wakeup.

## Wakeups

A decision can include a request to be woken up after a delay. In Python:

```python
from datetime import timedelta
from parlando_agent_sdk import Decision, WakeupRequest

async def decide(self, reason):
    if reason.kind == "wakeup_due":
        return Decision(message="Are you still there? Tell me which item goes in the next slot.")
    # Respond normally, and prompt the participant if nothing happens for 30 seconds.
    decision = self.pending or Decision()
    self.pending = None
    return Decision(action=decision.action, message=decision.message,
                    wakeup=WakeupRequest.after(timedelta(seconds=30)))
```

Each agent has at most one pending wakeup. `WakeupRequest.after(delay)` replaces any pending wakeup with a new one; `WakeupRequest.cancel()` removes it; a decision without a wakeup leaves the pending wakeup unchanged. In the example, every decision restarts the 30-second timer, so the prompt is sent only after 30 seconds in which nothing has happened that led to a decision.

In Rust, the corresponding calls are `Response::wake_after(duration)` and the field `wakeup: Some(WakeupRequest::Cancel)`.

Wakeups are also the way to delay a response deliberately. An agent that has decided to move can store the move, request a wakeup after a short delay, and return the move when the wakeup falls due. This is useful in speech experiments, where an agent that answers the instant a transcript arrives may respond to an utterance that the participant had not finished.

Wakeups exist only in sessions with a human participant. Agent–agent runs reject them, because the schedule, not the clock, determines who acts.

## Time limits

Callbacks have no time limit: Parlando waits for each one to return. An agent that wants to act later returns immediately with a wakeup.

The session's **idle timeout** (1,800 seconds by default) ends a session in which no meaningful activity has occurred. An agent that only ever waits for its partner does not prevent this.

## Schedules in agent–agent runs

When both players are agents, there is no participant whose input would trigger decisions, and a clock-based model would make runs depend on machine speed. Agent–agent runs therefore use an **activation schedule** that determines which agent is asked to decide next. Every call has the reason `scheduled`. The schedule is chosen in the run file:

```yaml
schedule:
  kind: alternate_after_action
  first: player_a
```

Two schedules are available.

| Schedule | Control passes to the other agent after |
| --- | --- |
| `alternate_after_action` | an accepted action or a yield. After a message or a rejected action, the same agent is asked again. |
| `alternate_every_response` | every response, including a message, a rejected action, or a yield. |

A **yield** is an empty decision. Under both schedules, a session ends when the two agents yield consecutively, because neither has anything more to contribute.

For most games, `alternate_after_action` is appropriate: it lets an agent send one or more messages before it commits to an action, which resembles turn-taking in dialogue. In the Pantry evaluation in [Evaluate agents without participants](evaluate-agents-without-participants.md), the scripted Director sends an instruction, yields, and thereby passes control to the Builder, which may ask a question (keeping control), yield, receive the answer, and then move.

`alternate_every_response` makes every message cost a turn. It suits studies in which the agents should strictly alternate utterances.

An agent written for human partners usually also works under a schedule, but it should not rely on being asked after each delivery. Under `alternate_after_action`, an agent that has just sent a message is asked again immediately; it must yield if it has nothing further to say, or it will keep control indefinitely until a limit ends the session.

The schedule determines who is asked; it does not determine which actions are legal. If a game has turns, its rules still reject an action by the wrong role.

Run files also set limits on the number of decisions, actions, messages, and rejected actions per session; see [Agent–agent run files](../../reference/agent-run-files.md).
