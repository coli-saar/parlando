# Agent–agent run files

A run file specifies an agent–agent run: which agents play which sessions of a game, optionally how one of them is trained, and where the results go. `parlando run RUN_FILE` executes it ([CLI](cli.md#parlando-run)); a Rust launcher executes it when training is involved. [Evaluate agents without participants](../guides/agents/evaluate-agents-without-participants.md) and [Train an agent with reinforcement learning](../guides/agents/train-with-reinforcement-learning.md) explain the use; this page specifies the format `parlando-agent-experiment/v1` as of Parlando 0.8.0. Unknown fields are rejected.

## Top level

| Field | Required | Meaning |
| --- | --- | --- |
| `schema` | yes | Must be `parlando-agent-experiment/v1` |
| `game` | yes | `id`: the game ID. It must match the game package that the run uses. |
| `secrets` | no | Named secrets and the environment variables they are read from |
| `agents` | yes | Named agent definitions |
| `sessions` | see below | Sessions to play for evaluation |
| `training` | see below | Sessions to play for training, and the training cadence |
| `validation` | no | Held-out sessions played during training; requires `training` |
| `schedule` | yes | Which agent is asked to decide next |
| `limits` | no | Per-session bounds |
| `execution` | no | How sessions are executed |
| `output` | yes | Result directory and trace level |

A run file must contain `sessions`, `training`, or both.

## `secrets`

```yaml
secrets:
  llm_api_key:
    environment: LLM_API_KEY
```

Each key names a secret (without the `game.` prefix) and `environment` the environment variable from which `parlando run` reads its value. Agent settings refer to secrets as `game.KEY`, as in a hosted experiment.

## `agents`

```yaml
agents:
  builder:
    factory: remote_grpc
    settings:
      endpoint: http://127.0.0.1:50051
  terse_director:
    factory: remote_grpc
    settings:
      endpoint: http://127.0.0.1:50052
      config_yaml: |
        style: terse
```

Each entry defines a named agent:

| Field | Required | Meaning |
| --- | --- | --- |
| `factory` | yes | The factory ID: `remote_grpc` for a remote agent, or the ID of a local agent passed with `--agent` or `--manifest` |
| `settings` | no | The factory's settings; for `remote_grpc`, `endpoint` and `config_yaml`. Default `{}`. |
| `checkpoint` | for learners | The checkpoint to start from, for a factory that is registered as a learner. When `remote_grpc` is registered as the learner, every `remote_grpc` agent needs a checkpoint. |

The same factory may appear under several names with different settings. Each agent's identity, including a fingerprint of its settings, is recorded in the results.

## Scenarios and seats

`sessions`, `training`, and `validation` share the same structure for selecting sessions:

| Field | Required | Meaning |
| --- | --- | --- |
| `scenarios` | yes | A non-empty list of scenarios |
| `seats` | yes | `player_a` and `player_b`: the names of the agents that play role A and role B |
| `mirror_roles` | no | If `true`, every session is also played with the roles exchanged. Default `false`. |

Each scenario has the fields

| Field | Required | Meaning |
| --- | --- | --- |
| `name` | yes | Name recorded in the results |
| `config` | yes | The game configuration; validated against the game before the run starts |
| `seeds` | yes | A non-empty list of session seeds; each produces one session |
| `repetitions` | no | Number of times each seed is played. Default 1. |

A scenario with five seeds, two repetitions, and mirrored roles therefore produces 5 × 2 × 2 = 20 sessions.

## `training`

| Field | Meaning |
| --- | --- |
| `learner` | Name of the agent that is trained. Its factory must be registered as a learner, and it must occupy at least one seat. |
| `scenarios`, `seats`, `mirror_roles` | The training sessions, as above |
| `epochs` | Number of sweeps over the training sessions; > 0 |
| `checkpoint_every_epochs` | Epochs between two training updates; > 0, and `epochs` must be divisible by it |
| `reward` | `kind`: a reward function registered by the launcher; `parameters`: its settings, default `{}` |

## `validation`

| Field | Meaning |
| --- | --- |
| `scenarios`, `seats`, `mirror_roles` | The validation sessions, as above. The learner must occupy a seat. |
| `every_checkpoints` | Number of checkpoints between two validations; > 0 |

## `schedule`

| Field | Meaning |
| --- | --- |
| `kind` | `alternate_after_action` or `alternate_every_response` |
| `first` | `player_a` or `player_b`: the role asked first |
| `parameters` | Must be empty for both built-in schedules |

With `alternate_after_action`, an agent keeps the turn after it has sent a message or had an action rejected, and the turn passes to the partner after an accepted action or a response with neither action nor message. With `alternate_every_response`, the turn passes after every response. Under both schedules, the session ends as *quiescent* when both agents in turn respond with neither action nor message. [Control when an agent acts](../guides/agents/control-when-an-agent-acts.md) compares the schedules with the timing of live sessions.

## `limits`

| Field | Default | Meaning |
| --- | --- | --- |
| `decisions` | 200 | Calls to the agents' decide callback per session |
| `accepted_actions` | 100 | Accepted actions per session |
| `messages` | 200 | Messages per session |
| `rejected_actions` | 10 | Rejected actions per session |

All limits must be positive. A session that reaches a limit ends with the corresponding status (see below).

## `execution`

| Field | Default | Meaning |
| --- | --- | --- |
| `concurrency` | 1 | Number of sessions played at the same time; > 0 |
| `fail_fast` | `false` | Stop the run at the first unsuccessful session. Implies a concurrency of 1. |
| `wasm_metering` | `fuel` | `fuel` gives every call into the game a fixed computation budget, so that a looping game fails instead of hanging. `none` disables the budget. |

## `output`

| Field | Required | Meaning |
| --- | --- | --- |
| `directory` | yes | Result directory, relative to the current directory |
| `trace` | no | `results` (default): only the outcome of each session. `decisions`: also every decision, with its action, message, and rejection. `full`: additionally the acting role's view at each decision. |

## Results

The result directory contains

```text
run.json                 the run: run file, game, and component digest
results/sha256-….json    one file per session
```

and, for training runs, one record per training update. Each session result has a `status`:

| Status | Meaning |
| --- | --- |
| `completed` | The game ended with a completion |
| `quiescent` | Neither agent acted any more |
| `decision_limit`, `action_limit`, `message_limit`, `rejection_limit` | The respective limit was reached |
| `failed` | An agent could not be created or a callback failed |

`completed`, `quiescent` and `rejection_limit` count as successful, because they result from the agents' own play; the other limits and `failed` count as failed in the summary that `parlando run` prints and stop a training run. When `rejection_limit` ends a training session, the learner's last step is a rejected action with `terminal` set, so the learner can assign its own penalty. Running the same file against an existing result directory resumes the run and skips the sessions whose results exist.
