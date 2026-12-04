# Manifests

A Parlando project is described by a manifest: `game.yaml` for a game, `agent.yaml` for a local agent. The `parlando` command reads the manifest in the current directory, or the one given with `--manifest`. A built package contains a reduced manifest of the same name. Unknown fields are rejected in all manifests. This page describes the fields as of Parlando 0.8.0.

The manifests contain only what the developer controls: identity, version, and how to build. Everything a host decides, such as an experiment's settings or credentials, belongs to the [experiment configuration](experiment-configuration.md).

## Game project: `game.yaml`

```yaml
id: pantry
name: Pantry
version: 0.1.0
python:
  module: game
  sdk_path: ../../parlando-python-sdk
client_project: client
scenarios: scenarios.yaml
```

| Field | Required | Meaning |
| --- | --- | --- |
| `id` | yes | The game ID. It starts with a lowercase letter and consists of up to 64 lowercase letters, digits, and dashes. `admin`, `api`, and `health` are reserved. The ID is part of every participant URL and cannot change once a game is installed. |
| `name` | yes | Display name in the dashboard |
| `version` | yes | Semantic version, for example `0.1.0`. Recorded with every session as `game_version`. |
| `cargo_manifest` | one source | Path of the `Cargo.toml` of a game written in Rust |
| `python` | one source | A game written in Python, with the fields `module` (the module that defines the game) and optionally `sdk_path` (a local checkout of the Python game SDK, used instead of the installed package) |
| `component` | one source | Path of a prebuilt WebAssembly component, for a game written in another language. Ignored when `cargo_manifest` or `python` is given. |
| `client_project` | no | Directory of the participant interface's npm project. `parlando build` runs `npm run build` there and packages the resulting `dist/` directory. |
| `client_dist` | no | Directory of an already built participant interface. Used when `client_project` is absent. It must contain `index.html`. |
| `scenarios` | no | Path of the [scenario file](scenario-files.md) that `parlando test` runs |

At least one of `cargo_manifest`, `python`, and `component` must be given, and `cargo_manifest` and `python` exclude each other. All paths are relative to the manifest. A Python game is compiled with `componentize-py` 0.25.1, which must be installed in the active Python environment.

## Game package: `game.yaml` in the ZIP

`parlando build` writes `dist/ID-VERSION.zip`. The archive contains

```text
game.yaml      reduced manifest
game.wasm      the compiled game
client/        the participant interface (if the game has one)
```

and its `game.yaml` has only the fields

```yaml
id: pantry
name: Pantry
version: 0.1.0
component: game.wasm
client_dist: client
```

A host accepts a package only if it contains exactly one manifest, the component it names, and, if `client_dist` is given, an `index.html` in that directory. The **package revision** shown on the host is the SHA-256 hash of the archive's content; two uploads with the same version but different content have different revisions.

## Local agent project: `agent.yaml`

`parlando agent new` creates the project and its manifest:

```yaml
game: pantry
dependency:
  source: ../pantry/dist/pantry-0.1.0.zip
  version: 0.1.0
  sha256: f533038a060298353f49f614a76bbf1ab272ed97dea34942fc3dd85f6db3fe37
bindings: src/game.rs
id: pantry.literal_builder
name: Literal Builder
version: 0.1.0
cargo_manifest: Cargo.toml
```

| Field | Required | Meaning |
| --- | --- | --- |
| `game` | yes | ID of the game the agent plays |
| `dependency` | no | The game package that the agent was generated against: `source` (path relative to the manifest, or an HTTP(S) URL), `version`, and `sha256` of the archive. `parlando build` and `parlando check` verify the agent against exactly this package. |
| `bindings` | no | Path of the generated Rust types for the game's views, actions, observations, and completion. `parlando agent set-game` regenerates them. |
| `id` | yes | The agent's factory ID. It appears in the dashboard's **Agent** list and in the export as `factory_id`. |
| `name` | yes | Display name |
| `version` | yes | Semantic version; reported as `agent_version` |
| `cargo_manifest` | one source | Path of the agent's `Cargo.toml` |
| `component` | one source | Path of a prebuilt agent component |
| `features` | no | Cargo features enabled for the build; requires `cargo_manifest` |

## Agent package: `agent.yaml` in the ZIP

`parlando build` writes `dist/agent-ID-VERSION.zip`, which contains `agent.wasm` and the reduced manifest

```yaml
game: pantry
id: pantry.literal_builder
name: Literal Builder
version: 0.1.0
component: agent.wasm
```

An agent package is installed on a host for the game it names; see [Install games and agents](../guides/run/install-games-and-agents.md).

## Remote agents

A remote agent is a separate program and has no manifest. Its identity in the export is that of the `remote_grpc` factory; see [Pair participants with an agent](../guides/run/pair-participants-with-an-agent.md).
