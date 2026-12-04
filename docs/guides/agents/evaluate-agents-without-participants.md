# Evaluate agents without participants

An **agent–agent run** plays sessions in which both roles are taken by agents. It uses the same compiled game as the live experiment, so the agents are bound by the same rules and receive the same views and observations as they would with a participant. It does not use a browser, the host, or the experiment database. Instead, `parlando run` reads a **run file** that lists the agents and the sessions to play, executes the sessions, and writes one JSON result per session.

Agent–agent runs serve several purposes in a study: testing an agent before participants meet it, comparing agents or agent settings on the same set of game instances, producing synthetic baselines against which human dialogues can be compared, and training agents with reinforcement learning ([Train an agent with reinforcement learning](train-with-reinforcement-learning.md)).

This guide evaluates the Pantry practice Builder against a scripted Director. Both agents and the run file are in [`games/pantry`](../../../games/pantry).

## A scripted partner

The Builder needs a Director. [`agent/scripted_director.py`](../../../games/pantry/agent/scripted_director.py) is a remote agent that describes the target one slot at a time and waits until the Builder has changed the shelf before it describes the next. Its setting `style` controls how much it says. With `style: explicit`, it names color and kind ("Put the blue tin in slot 1."). With `style: terse`, it names only the color ("Slot 1: the blue one."), which forces the Builder to ask; the Director then answers with the kind.

```python
async def decide(self, reason):
    if self.answer:                      # the Builder asked a question
        message, self.answer = self.answer, None
        return Decision(message=message)
    if not self.ready:                   # wait until the Builder has moved
        return Decision()
    self.ready = False
    if self.next_slot == len(self.target):
        return Decision(message="That's it, we're done.")
    item = self.target[self.next_slot]
    self.next_slot += 1
    if self.style == "terse":
        return Decision(message=f"Slot {self.next_slot}: the {item.split()[0]} one.")
    return Decision(message=f"Put the {item} in slot {self.next_slot}.")
```

A scripted partner of this kind is a controlled stimulus: it produces the same instructions for the same target every time, so differences between runs are attributable to the agent under test.

## The run file

[`evaluation.yaml`](../../../games/pantry/evaluation.yaml) defines the agents, the sessions, the schedule, and the output:

```yaml
schema: parlando-agent-experiment/v1

game:
  id: pantry

agents:
  explicit_director:
    factory: remote_grpc
    settings:
      endpoint: http://127.0.0.1:50052
      config_yaml: "style: explicit"
  terse_director:
    factory: remote_grpc
    settings:
      endpoint: http://127.0.0.1:50052
      config_yaml: "style: terse"
  builder:
    factory: remote_grpc
    settings:
      endpoint: http://127.0.0.1:50051

sessions:
  scenarios:
    - name: three-slots
      config: { slots: 3 }
      seeds: [1, 2, 3, 4, 5]
  seats:
    player_a: terse_director
    player_b: builder
  mirror_roles: false

schedule:
  kind: alternate_after_action
  first: player_a

execution:
  concurrency: 4

output:
  directory: results/terse-director
  trace: decisions
```

**`agents`** gives each agent a name and selects its **factory**. `remote_grpc` is the remote-agent factory; its settings are the `endpoint` and an optional `config_yaml`, which reaches the agent as `context.settings`. A local agent is selected by its factory ID, such as `pantry.literal_builder`. The two Directors above are the same program with different settings.

**`sessions`** defines the sessions. Each **scenario** has a game configuration and a list of seeds; every seed produces one session, and `repetitions` plays each seed several times. Because the game draws the target from the seed, the five seeds produce five shelves, and the same seeds produce the same shelves in every run. **`seats`** assigns agents to roles. With `mirror_roles: true`, every session is also played with the roles exchanged, which is useful when both agents can play both roles.

**`schedule`** determines which agent is asked to decide next, as described in [Control when an agent acts](control-when-an-agent-acts.md).

**`output`** names the result directory and the **trace level**: `results` stores only the outcome of each session, `decisions` also stores every decision, and `full` also stores the view on which each decision was based.

[Agent–agent run files](../../reference/agent-run-files.md) lists all fields, including the per-session limits.

## Running the evaluation

Start both agents, each in its own terminal:

```sh
agent-env/bin/python agent/practice_builder.py     # port 50051
agent-env/bin/python agent/scripted_director.py    # port 50052
```

Then run the file from the game directory:

```sh
parlando run evaluation.yaml
```

```text
Run 2431a97e-fec1-4461-a5fa-442f0cb09b24 finished: 5 planned, 5 completed, 0 failed, 0 skipped.
Checkpoints: 0
Results: results/terse-director
```

`parlando run` uses the package in `dist/` that matches `game.yaml`. To evaluate another build, pass it with `--package`. Local agent packages are added with `--agent`, once per package; in a local agent's project directory, `parlando run evaluation.yaml --manifest agent.yaml` builds the agent and uses the game package pinned in its `agent.yaml`.

## Results

The result directory contains `run.json`, which identifies the run file, the game, and the SHA-256 digest of the game component, and one file per session in `results/`. A session result records the scenario, the seed, both agents with their roles and settings fingerprints, the outcome, counters, and the trace:

```json
{
  "scenario": "three-slots",
  "game_version": "0.1.0",
  "game_seed": 2,
  "agents": [
    { "key": "terse_director", "factory": "remote_grpc", "role": "A",
      "settings_fingerprint": "sha256:bc55da1d…" },
    { "key": "builder", "factory": "remote_grpc", "role": "B",
      "settings_fingerprint": "sha256:de091072…" }
  ],
  "schedule": "alternate_after_action",
  "status": "completed",
  "completion": {
    "correct": 3, "slots": 3, "moves": 3,
    "target": ["red jar", "green tin", "green jar"],
    "shelf": ["red jar", "green tin", "green jar"]
  },
  "decisions": 24,
  "accepted_actions": 4,
  "rejected_actions": 0,
  "messages": 13,
  "trace": [
    { "decision": 1, "role": "A", "reason": "scheduled",
      "response": { "type": "message", "message": "Slot 1: the red one." } },
    { "decision": 2, "role": "A", "reason": "scheduled",
      "response": { "type": "yield" } },
    { "decision": 3, "role": "B", "reason": "scheduled",
      "response": { "type": "message", "message": "Do you mean the red jar or the red tin?" } },
    …
  ]
}
```

The results are ordinary JSON files and can be analyzed with any tool. [`analysis/summarize_run.py`](../../../games/pantry/analysis/summarize_run.py) tabulates success, actions, messages, and the Builder's questions. Running the evaluation once with each Director gives:

```text
$ python analysis/summarize_run.py results/explicit-director
seed  status     correct  actions  messages  questions
   1  completed  3/3            4         7          0
   …
5 of 5 sessions solved; 0.0 Builder questions per session on average.

$ python analysis/summarize_run.py results/terse-director
seed  status     correct  actions  messages  questions
   1  completed  3/3            4        13          3
   …
5 of 5 sessions solved; 3.0 Builder questions per session on average.
```

The Builder solves every shelf in both conditions. Against the terse Director, it asks one clarification question per slot, as intended. A Builder that guessed instead of asking would show fewer questions and fewer correct slots.

To compare conditions, change `seats` and `output.directory` and run again. Each run plays the same seeds, so the conditions are compared on identical game instances.

## Resuming and repeating runs

Running the same file against the same output directory resumes the run: sessions with a result are skipped, including failed ones. Resuming requires the same run file and the same game package. To draw a new sample, use a new output directory.

A failed session, for example because an agent exceeded a limit or a remote agent was unreachable, has `status: failed` and a `diagnostic`. With `execution.fail_fast: true`, the run stops at the first failure.

## Recording what was evaluated

The result identifies a remote agent by its factory and its settings fingerprint, not by its code: two versions of a Python agent with identical settings have the same fingerprint. Include a version in the agent's settings, such as `config_yaml: "version: 3\nstyle: terse"`, and keep the agent's source under version control with the results. A local agent's result also records the SHA-256 digest of its component.

The trace level `full` stores the views that agents received. Views and messages can contain material from the study, so store result directories with the same care as other study data.

## Language models in agent–agent runs

An agent that calls a language model can be evaluated in the same way. Agent callbacks have no time limit, and `execution.concurrency` sets how many sessions run in parallel, which determines the load on the model server. Model output is not deterministic unless the provider supports seeded sampling, so a rerun of the same file can produce different dialogues; record the model and its settings with the results.
