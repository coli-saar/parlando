# Train an agent with reinforcement learning

Reinforcement learning (RL) in Parlando extends [agent–agent runs](evaluate-agents-without-participants.md). The sessions, agents, and schedules are the same; the run additionally assigns rewards to the learner's actions, groups the resulting trajectories into training updates, hands each update to the learner, and continues with the checkpoint that the learner returns. Because the learner plays the compiled game through the same interface as in a live experiment, a trained policy can be paired with participants without adaptation.

This guide describes the division of labor between Parlando and the learner, the three components that an RL setup requires, and the training section of the run file. Unlike evaluation runs, training runs cannot be started with `parlando run` alone, because the reward function is compiled Rust code: they need a small launcher program.

## Division of labor

Parlando owns the **experiment cadence**. It plays the training scenarios, records a trajectory step for each of the learner's actions, assigns rewards, groups the steps into updates, switches to each new checkpoint, and plays held-out validation scenarios at a fixed interval. All of this is determined by the run file and recorded in the result directory, so a training run can be resumed after an interruption and reported precisely.

The learner owns the **policy**. It decides how a view is encoded for the model and how the model's output becomes an action, it performs the optimization, and it stores the checkpoints. Parlando treats checkpoints as opaque identifiers.

The game owns the **environment**. Its rules decide which actions are legal and what each role perceives. The authoritative state never reaches the learner.

## The three components

### A reward function

A reward function receives the game before and after each of the learner's accepted actions, the acting role, the action, and the completion if the action ended the game. It returns one reward for each role. It is written in Rust against the `parlando` crate and registered with the launcher. One game can support several reward functions; the run file selects one by its ID and passes it parameters.

The following reward function gives both Pantry roles the fraction of correct slots when the game ends, and nothing before:

```rust
use parlando::{component::{ComponentValue, GameFrame}, PlayerRole, RewardFunction, RoleRewards};

#[derive(serde::Deserialize)]
struct Outcome {
    correct: u64,
    slots: u64,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ShelfAccuracy {
    scale: f64,
}

impl RewardFunction for ShelfAccuracy {
    fn id(&self) -> &'static str { "shelf_accuracy" }
    fn version(&self) -> &'static str { "1" }

    fn configure(&self, parameters: &serde_json::Value) -> anyhow::Result<Self> {
        let reward: Self = serde_json::from_value(parameters.clone())?;
        anyhow::ensure!(reward.scale.is_finite() && reward.scale > 0.0, "scale must be positive");
        Ok(reward)
    }

    fn rewards(
        &self,
        _before: &GameFrame,
        _after: &GameFrame,
        _actor: PlayerRole,
        _action: &ComponentValue,
        completion: Option<&ComponentValue>,
    ) -> RoleRewards {
        let score = completion
            .and_then(|value| value.decode::<Outcome>().ok())
            .map(|outcome| self.scale * outcome.correct as f64 / outcome.slots as f64)
            .unwrap_or(0.0);
        RoleRewards { player_a: score, player_b: score }
    }
}
```

The frames give access to both roles' views and to the action's metadata, so intermediate rewards are also possible; for Pantry, the metadata's `correct_slots` after each move would support a shaped reward. Only the numeric rewards enter the trajectory.

### A learner

A learner implements `RLAgent`. It exposes each checkpoint as an ordinary agent factory, which Parlando uses to play sessions with that checkpoint, and it implements `train`, which receives a batch of trajectory steps and a base checkpoint and returns a new checkpoint.

The learner can be written in Rust, or it can run in a separate Python process. For a Python learner, the launcher registers Parlando's remote agent as the RL agent, and the Python process serves two gRPC services on the same address: the agent service, which plays sessions with a given checkpoint, and the learner service, which trains:

```python
import asyncio
import grpc
from parlando_agent_sdk import Agent, Context, Learner, add_agent_service, add_learner_service


class Policy(Agent):
    def __init__(self, context: Context) -> None:
        self.model = load_checkpoint(context.checkpoint_id)  # your code
        ...


class Trainer(Learner):
    async def train(self, update_id, base_checkpoint_id, completed_epochs, steps, settings):
        # steps: list of dicts with observation, action, accepted, rewards, next_observation, ...
        new_checkpoint = update_model(base_checkpoint_id, steps, settings)  # your code
        return new_checkpoint  # an identifier, for example a directory name


async def main():
    server = grpc.aio.server()
    add_agent_service(server, lambda context: Policy(context))
    add_learner_service(server, Trainer())
    server.add_insecure_port("127.0.0.1:50051")
    await server.start()
    await server.wait_for_termination()

asyncio.run(main())
```

Each step contains the learner's view before the action, the action, whether it was accepted, the rejection if it was not, the rewards of both roles, the view after the action, a terminal flag (set when the game completes or when the session ends because the learner reached the rejected-action limit, in which case the step has `accepted` false and no rewards), and identifiers of the run, session, decision, scenario, role, and checkpoint. Only action decisions produce steps; messages and yields do not. Observations that the learner received between two of its decisions are not part of the step, so a learner that depends on them must record them itself.

`train` must be idempotent with respect to `update_id`: after an interruption, Parlando may present the same update again, and the learner must then return the same checkpoint.

### A launcher

The launcher is a Rust program that loads the game component, registers the agents, the learner, and the reward function, and runs the file:

```rust
use parlando::{agent::grpc::RemoteAgent, component::LoadedGame, ExperimentFile, ExperimentRunner, GameMetadata};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let experiment = ExperimentFile::read("training.yaml").await?;
    let game = LoadedGame::load_with_metering("game.wasm", experiment.wasm_metering())?;
    let metadata = GameMetadata {
        id: "pantry".into(),
        name: "Pantry".into(),
        version: semver::Version::parse("0.1.0")?,
        build_manifest: serde_json::json!({}),
    };
    let summary = ExperimentRunner::new(metadata, game)?
        .rl_agent(RemoteAgent::new())?       // the Python learner, and any other remote agents
        .reward(ShelfAccuracy { scale: 1.0 })?
        .run_file(experiment)
        .await?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
```

`game.wasm` is the component inside the game package. Opponents can be any registered factory, such as scripted Rust agents registered with `.agent(...)`. A factory ID can be registered only once. Once `RemoteAgent` is registered as the learner, the factory `remote_grpc` belongs to it, and every agent in the run file that uses `remote_grpc` must name a `checkpoint`. For a remote opponent that is not trained, any fixed identifier will do: it reaches the opponent as `context.checkpoint_id`, and the opponent may ignore it.

## The training section of the run file

A training run replaces or complements `sessions` with `training` and, optionally, `validation`:

```yaml
schema: parlando-agent-experiment/v1

game:
  id: pantry

agents:
  learner:
    factory: remote_grpc
    checkpoint: initial
    settings:
      endpoint: http://127.0.0.1:50051
      config_yaml: "learning_rate: 0.0001"
  director:
    factory: remote_grpc
    checkpoint: scripted           # required for remote_grpc in a training run; never trained
    settings:
      endpoint: http://127.0.0.1:50052
      config_yaml: "style: terse"

training:
  learner: learner
  scenarios:
    - name: train
      config: { slots: 3 }
      seeds: [1, 2, 3, 4, 5, 6, 7, 8]
  seats:
    player_a: director
    player_b: learner
  epochs: 20
  checkpoint_every_epochs: 2
  reward:
    kind: shelf_accuracy
    parameters: { scale: 1.0 }

validation:
  scenarios:
    - name: held-out
      config: { slots: 4 }
      seeds: [1001, 1002, 1003, 1004]
  seats:
    player_a: director
    player_b: learner
  every_checkpoints: 2

schedule:
  kind: alternate_after_action
  first: player_a

execution:
  concurrency: 8

output:
  directory: results/training
  trace: results
```

One **epoch** is a complete sweep over the expanded training scenarios. Every `checkpoint_every_epochs` epochs, the steps collected since the last update are sent to the learner, and play continues with the returned checkpoint. Every `every_checkpoints` checkpoints, the validation scenarios are played with the current checkpoint; their results are kept separately and never enter training. In the example, 20 epochs produce ten updates and five validations. `epochs` must be divisible by `checkpoint_every_epochs`.

The learner must occupy at least one seat in training and in validation. For self-play, assign it to both seats: the runner then creates two agents with the same checkpoint and records steps for both roles.

## Outputs and resumption

In addition to the session results, the output directory contains a numbered record of each update, linking the update ID, the base checkpoint, and the returned checkpoint. These records are Parlando's account of the training history; the model checkpoints themselves are stored by the learner. Running the same file against the same directory resumes the run from the last finalized update.

If an update fails, training stops, because there is no checkpoint to continue with. The sessions played so far remain available for diagnosis.

## Execution speed

Training plays many sessions, and the game component is executed for every action. By default, every call into a WebAssembly component is metered with a budget of 50 million instructions, which protects the host from games that do not terminate. For a trusted game in a training run, `execution.wasm_metering: none` removes the metering and can increase throughput; the setting applies to all sessions of the run. Compare the two modes on the same scenarios before relying on the difference, and use a new output directory when switching modes.
