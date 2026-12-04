# Migrate from Parlando 0.7.0 to 0.8.0

The release has four effects on downstream projects:

1. The two Python distributions are renamed.
2. Games, agents and browser clients no longer see submitted actions. A game reports what each role perceives of a transition as an *observation*, and every game, agent and participant client must be ported and rebuilt. This changes the game ABI (`parlando:game@5.0.0`), the agent ABI (`parlando:agent@2.0.0`), the remote-agent protocol (`parlando_agent_v6`) and the participant protocol (version 3).
3. The SQLite schema moves from version 17 to 18. The server converts it automatically at startup.
4. A game or agent can write to the session's research log, and a host can delete games and agents. Nothing is required of you to use these features.

Update all coordinated packages together, and rebuild every game, agent and participant client with 0.8.0. A package built against 0.7.0 does not load on a 0.8.0 host, and the reverse does not hold either.

## Database

The server upgrades each database it opens, so no manual conversion is needed. For the standalone server this is the file named by `database.url`. On a deployment host it is each game's research database at `<store>/games/<id>/game.sqlite`.

When the server starts on a schema-17 database it writes a consistent SQLite backup beside the file, named `<stem>.schema17-backup-<UTC timestamp>.sqlite`. It then applies one step in a transaction and checks the result with SQLite's integrity and foreign-key checks. The step renames the stored participant-result key `final_observation` to `final_view`. No information is lost.

While the upgrade runs, the server already listens. The root URL shows a progress bar, `/health` succeeds so platform health checks pass, and every other route, including sign-in, answers `503` until all databases are current. On a deployment host, a game whose database cannot be upgraded stays offline and the dashboard shows the reason; the other games start normally.

The backup temporarily doubles the database's disk use, and the server never deletes it. The backup is your rollback path: to return to 0.7.0, stop the server and restore the backup file. Do not open an upgraded database with a 0.7.0 server. Replay of sessions recorded before the upgrade is refused, because their recorded events lack observations and the component build they used is no longer installed.

## Update dependencies

Use version 0.8.0 of every Parlando package your project depends on.

For a custom Rust host or a Rust game, update `Cargo.toml` and refresh `Cargo.lock`:

```toml
[dependencies]
parlando = "0.8.0"
parlando-game-sdk = "0.8.0"
```

Pin `parlando-game-derive` to the same exact version if you depend on it directly. In a TypeScript participant client, update `package.json` and regenerate its lockfile:

```json
{
  "dependencies": {
    "@coli-saar/parlando-client": "^0.8.0"
  }
}
```

## Rename the Python distributions

The import names do not change: games still `import parlando_game_sdk` and remote agents still `import parlando_agent_sdk`. Only the distribution names in requirement files, `pyproject.toml` files and install commands change:

| Before | After |
| --- | --- |
| `parlando-python-sdk` | `parlando-game-sdk` |
| `parlando-agent-sdk` | `parlando-remote-agent` |

Do not keep both names in one environment. Remove the old distribution before installing the new one:

```sh
python -m pip uninstall parlando-python-sdk parlando-agent-sdk
python -m pip install parlando-game-sdk==0.8.0 parlando-remote-agent==0.8.0
```

The old names are not aliases.

## Port games to observations

A view stays a function of the state alone. An *observation* is what one role perceives of one accepted transition. The host never shows a submitted action to any role, so a game that wants its partner to notice something now reports it as an observation instead of letting the action travel.

For a Rust game that implements the `Game` trait in `parlando_game_sdk`:

- Declare `type ObservationA` and `type ObservationB`. Use `()` when a role never receives one.
- `Game::step` returns `Result<Observed<Self::ObservationA, Self::ObservationB>, Rejection>` instead of `Result<(), Rejection>`. Return `Observed::none()` when neither role perceives anything beyond its view, and `Observed::none().with_a(...)` or `.with_b(...)` otherwise.
- Remove state that existed only to remember the last action for a role's benefit and report it through the observation.
- `GameFactory` and `LoadedGame` keep their names. The game now declares eight wire payloads instead of six, so hosts reject a build made with 0.7.0.

For a Python game, `Game` takes eight type arguments, `[Config, Action, ViewA, ViewB, ObservationA, ObservationB, Completion, Metadata]`, and `step` returns an `Observed` value (`Observed()` when no role perceives anything). Use `None` for an observation type the game never sends.

The notification rule is the same for every game. The acting role is always notified. The other role is notified only when it has an observation or the compact encoding of its view changed. A role that is not notified receives no packet and no agent callback.

## Port agents

The WIT world is `parlando:agent@2.0.0`. Rebuild each agent ZIP against the new game ZIP with `parlando agent set-game <new-game.zip>`.

For a Rust policy that implements the `Agent` trait in `parlando_game_sdk::agent`:

- Declare `type Observation` next to `type View` and `type Action`. A policy can play a seat only if both its view and observation layouts match that seat.
- The envelope that `observe` receives is now `Delivery<Observation, View>` (formerly `Observation<Action, View>`).
- `Transition` has `observation: Option<O>`, `view` and `own_action: bool`. The `actor` and `action` fields are gone. `own_action` is true exactly when the transition accepts the policy's own action; a policy that tracked its guesses can drop them.

For a remote Python agent, the gRPC service is `parlando_agent_v6`. The `ObserveTransition` and `ObserveMessage` RPCs are removed. In `parlando_agent_sdk`:

- `Observation` is renamed to `Delivery`.
- `observe_transition(observation, view)` replaces `observe_transition(actor, action, observation)`. The first argument is `NO_OBSERVATION` when the game reported none for this seat, and `None` when it reported the unit observation (JSON null). Test with `observation is NO_OBSERVATION`.
- `Transition.own_action` is available when you override `observe` instead of `observe_transition`.

For a custom Rust host that implements `parlando::agent::Agent`, `observe_transition` receives `(observation, view)` and `None` when the game reported no observation.

Agents trained or evaluated with reinforcement learning receive views only. The `TrainingBatch` v1 format does not carry observations, so observations delivered between learner decisions are absent from trajectories.

## Port browser clients

Rebuild every participant client with `@coli-saar/parlando-client` 0.8.0. The client speaks participant protocol version 3 and refuses a server on version 2.

In TypeScript:

- `snapshot.observation` is renamed `snapshot.view`, and the participant result field `final_observation` is renamed `final_view`. The generic parameters of `GameSnapshot`, `ParticipantApp`, `SessionReplay` and `ReplayFrame` list the view type first and take the observation type as a new final parameter.
- `snapshot.transition` is `null` or `{ id, observation? }`. It no longer carries the actor or the action. `observation` is present exactly when the game reported one for this role.
- `snapshot.act(action)` returns a promise of an `ActResult`: `{ status: "accepted", observation? }`, `{ status: "rejected", code }` or `{ status: "superseded" }`. A superseded action was not sent, or its connection was replaced before an answer arrived. Treat the next view as authoritative.
- Replay frames contain only the transitions the role was notified of.

The server answers every submission on the submitter's socket exactly once: with a transition that carries its `submission_id` or with `action_rejected`. Host-side failures such as `invalid_action` and `action_too_large` now arrive the same way. Games using the client library need no code for submission IDs.

Games can also write to the session log from the browser with `snapshot.log(text)`. A host must run 0.8.0 or later before it serves a game that does this.

## Deployment hosts and configuration

- Update the host before you upload packages built with 0.8.0. A game with the new SDK imports `parlando:game/logging` when it logs, and every Python game built with 0.8.0 imports it. A 0.7.0 host rejects those games.
- After the update, stored games that were built for the old ABI are disabled instead of preventing the host from starting. The dashboard lists them with the load error and `/health` stays up. Redeploy a current build under the same game ID; it replaces the disabled entry. Installed agents of a disabled game are dropped and must be redeployed against the new game.
- Uploading a game fails with `409 Conflict` when installed agents cannot run on it. `parlando deploy` asks whether to delete them in an interactive terminal, or you can pass `--delete-incompatible-agents`.
- `parlando delete game|agent` and the dashboard's **Delete** buttons remove a game or an agent. Research data survives a game deletion unless you add `--data`.
- Custom hosts that call `deployment::deploy` must pass the new `delete_incompatible_agents` argument.
- The game dashboard now enables speech recognition when you switch an experiment to Speech and warns while it is off. Saved configuration files keep their values.

No YAML configuration key changed meaning.

## Checklist

Validate the upgrade end to end with these steps.

1. Run `parlando --version` and confirm `0.8.0`.
2. Port each game to observations, then run `parlando test` and `parlando build`, and `parlando check --package` on the printed ZIP.
3. Rebuild each agent with `parlando agent set-game` and `parlando build --manifest agent.yaml`, and check its ZIP. For a remote agent, update its environment and confirm `python -c "import parlando_agent_sdk"` succeeds.
4. Rebuild the participant client and confirm that `npm test` and your type check pass.
5. Copy a schema-17 database or host store to a scratch location, start the server on the copy, watch the progress bar finish, and sign in. Confirm that the backup file exists beside it.
6. Deploy the game and agent ZIPs to a host and play one session to completion in two browsers. Open the session in the dashboard timeline.
