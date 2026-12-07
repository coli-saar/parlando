# Command-line interface

The `parlando` command builds and tests games and agents, runs agent–agent experiments, uploads packages, and runs hosts. This page lists its commands and options as of version 0.8.0. `parlando COMMAND --help` prints the same information.

Every command accepts `--json`. With it, the command writes one JSON object to standard output, `{"ok": true, "command": ..., "result": ...}` on success and `{"ok": false, "error": {"code": ..., "message": ...}}` on failure, and diagnostics go to standard error. Use it in scripts.

## Projects

Commands that operate on a project look for `game.yaml` and then `agent.yaml` in the current directory. `--manifest PATH` selects a manifest explicitly, which is necessary in a directory that contains both.

### `parlando new`

```text
parlando new [--lang rust|python] [--path DIR] [--sdk-path DIR] ID
```

Creates a playable game project with the game ID `ID`: the rules, a participant interface, a scenario, and tests.

| Option | Meaning |
| --- | --- |
| `--lang` | `rust` (default) or `python` |
| `--path` | Destination directory; default: the ID |
| `--sdk-path` | Use a local checkout of the SDK instead of the published package |

### `parlando build`

```text
parlando build [--manifest PATH]
```

Compiles a game or a local agent and writes its package to `dist/`: `dist/ID-VERSION.zip` for a game, `dist/agent-ID-VERSION.zip` for an agent. For an agent, it first checks the agent against its pinned game package. The last line of the output, or `result.package` with `--json`, is the package's path.

### `parlando check`

```text
parlando check [--manifest PATH] [--package ZIP]
```

Validates a project, or with `--package` a built package, as the host would when installing it.

### `parlando test`

```text
parlando test [--manifest PATH]
```

For a game: runs the unit tests (`unittest` discovery in `tests/` for Python, `cargo test` for Rust), then compiles the component and runs the scenarios listed in `game.yaml`. For an agent: checks the agent's compatibility with its pinned game. See [Test a game](../guides/build/test-a-game.md) and [Scenario files](scenario-files.md).

## Agents

### `parlando agent new`

```text
parlando agent new --game ZIP_OR_URL [--name NAME] [--path DIR] [--sdk-path DIR] [--lang rust] ID
```

Creates a Rust project for a local agent with the factory ID `ID`, pinned to a built game package (a path or an HTTP(S) URL). The project's `src/game.rs` contains types generated from the game's declarations.

| Option | Meaning |
| --- | --- |
| `--game` | The game package; required |
| `--name` | Display name in the dashboard; default: the words of the ID |
| `--path` | Destination directory; default: the ID |
| `--sdk-path` | Use a local checkout of the Rust game SDK |

### `parlando agent set-game`

```text
parlando agent set-game [--manifest agent.yaml] ZIP_OR_URL
```

Pins the agent project to another game package, records its version and SHA-256 digest in `agent.yaml`, and regenerates the game types.

## Agent–agent runs

### `parlando run`

```text
parlando run [--package ZIP] [--manifest PATH] [--agent ZIP]... RUN_FILE
```

Runs or resumes the agent–agent run described by `RUN_FILE` ([Agent–agent run files](agent-run-files.md)) and writes the results to its output directory. The remote-agent factory `remote_grpc` is always available.

| Option | Meaning |
| --- | --- |
| `--package` | The game package; default: the package in `dist/` that matches `game.yaml` |
| `--manifest` | A game manifest, whose game is built and used, or an agent manifest, whose agent is built and registered and whose pinned game is used |
| `--agent` | A local agent package or a compiled agent component; may be repeated |

The command exits with a non-zero status if any session failed.

## Hosts

### `parlando login`

```text
parlando login [--server URL_OR_ALIAS] [--no-browser]
```

Signs in to a host's dashboard through the browser and stores a deployment credential in the operating system's keychain (macOS Keychain or the Linux Secret Service, which requires `secret-tool`). The sign-in link expires after five minutes. `--no-browser` prints the link instead of opening it.

### `parlando deploy`

```text
parlando deploy [--host URL_OR_ALIAS] [--delete-incompatible-agents] [--package ZIP | ZIP]
```

Uploads a game or agent package to a host. Without a package argument, it uploads the game package that matches `game.yaml`. It prints the package revision (`result.revision` with `--json`). An agent package must be uploaded after its game.

If agents installed for the game cannot play the new game package, the host refuses the upload and names them. In an interactive terminal, `parlando deploy` asks whether to delete them and continue; `--delete-incompatible-agents` does so without asking. A non-interactive run without the option fails.

### `parlando delete`

```text
parlando delete game [--host URL_OR_ALIAS] [--data] [--yes] GAME
parlando delete agent [--host URL_OR_ALIAS] [--yes] GAME AGENT
```

Removes a game, with all its agents, or one agent from a host. The command asks for confirmation unless `--yes` is given. Unfinished sessions of the game to which nobody is connected are ended first; a game with an experiment open for testing or intake, or with connected participants, cannot be deleted. Deleting a game keeps its research database, so that its experiments reappear if the game is installed again. `--data` also deletes the research database, with all participants, sessions, and results.

### `parlando serve`

```text
parlando serve [--bind ADDR] [--store DIR] [--public-url URL] [--admin-url URL] [--wasm-metering fuel|none]
```

Runs a host. See [Run Parlando on a server](../guides/run/run-parlando-on-a-server.md).

| Option | Default | Meaning |
| --- | --- | --- |
| `--bind` | `127.0.0.1:8000` | Address and port to listen on |
| `--store` | `.` | Directory for packages, databases, and accounts |
| `--public-url` | loopback | Origin under which participants reach the host |
| `--admin-url` | loopback | Origin of the dashboard; also `PARLANDO_ADMIN_URL` |
| `--wasm-metering` | `fuel` | `fuel` gives every call into a game a budget of 50 million instructions; `none` removes the budget |

## Server aliases

`~/.parlando/servers.yaml` maps names to host URLs and names a default:

```yaml
local: http://127.0.0.1:8000
lab: https://parlando.example.org
default: local
```

`--server` and `--host` accept a URL or an alias. Without the option, the alias named by `default` is used.

## Environment variables

| Variable | Used by | Meaning |
| --- | --- | --- |
| `PARLANDO_ADMIN_URL` | `serve` | Dashboard origin, as `--admin-url` |
| `PARLANDO_REMOTE_AGENT_ALLOWED_HOSTS` | `serve`, `run` | Comma-separated host names of remote agents that may be reached other than over loopback |
| `PARLANDO_REMOTE_AGENT_TOKEN` | `serve`, `run`, agent SDK | Shared secret with which the host authenticates to remote agents |
