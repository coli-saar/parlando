# Install games and agents on a host

A game reaches a host as a package, the ZIP file that `parlando build` writes to `dist/` ([Package a game](../build/package-a-game.md)). Local agents are packaged the same way. This guide describes the two ways of installing packages, from the dashboard and from the command line, and what the host checks when it receives one.

## From the dashboard

Sign in to the dashboard and open **Games**. Drop the package onto the area above the list of games, or click the area, choose the file, and confirm with **Upload package**. The host reads the game's ID from the package and lists the game. Its name links to the game's own dashboard at `/ID` on the dashboard address, from which experiments are created and run.

![The Games page after uploading two packages.](../../images/screenshots/dashboard-games.png)

The game IDs `admin`, `api`, and `health` are reserved.

## From the command line

`parlando deploy` uploads a package to a host. It is convenient during development and in scripts. The command authenticates with a dashboard account, so sign in once per host:

```sh
parlando login --server https://parlando.example.org
```

The command opens a page in the browser; sign in to the dashboard there and choose **Authorize CLI**. The link expires after five minutes. Use `--no-browser` to print the link instead. The credential is stored in the operating system's keychain (macOS Keychain or the Linux Secret Service).

Then, from the game's project directory:

```sh
parlando build
parlando deploy --host https://parlando.example.org
```

Without a file argument, `deploy` uploads the package that matches `game.yaml`. Another package can be given as an argument, such as `parlando deploy --host ... dist/agent-pantry.literal_builder-0.1.0.zip`. The command prints the package **revision**, a hash of its contents; with `--json`, it is in `result.revision`. Record it with the study.

### Host aliases

`~/.parlando/servers.yaml` gives hosts short names and sets a default:

```yaml
local: http://127.0.0.1:8000
lab: https://parlando.example.org
default: local
```

With this file, `parlando deploy` uploads to the local host and `parlando deploy --host lab` to the lab server. `parlando login --server lab` signs in to the lab server.

## Local agents

A local agent package is installed in the same way, after the game it belongs to. The host registers it under its game's ID. On the **Games** page, the arrow next to a game lists its installed agents. In an experiment's configuration, the agent then appears as a choice under **Players and agents**.

When the host receives an agent, it checks that the agent's declarations match those of the installed game. When it receives a new version of a game, it checks the installed agents against the new game in the same way and keeps them. If an agent no longer matches, the update is refused; rebuild the agent against the new game ([Write an agent](../agents/write-an-agent.md#local-agents-in-rust)) and install both.

Remote agents are not installed on the host. They run as separate services, and an experiment refers to them by their address.

## What the host checks

The host accepts a package only if its manifest is valid, and the component implements the Parlando game interface of the host's version. The host sets no limit on the size of a package or on how long its upload takes. A package built with an incompatible version of Parlando is refused with an explanation.

Installing the same file twice produces the same revision and changes nothing.

Installing a new version of a game replaces the current version: a host serves one version of each game at a time. The host refuses the replacement while an experiment of the game is in the testing or active state or while participants are connected to one of its sessions. [Update a game during a study](update-a-game-during-a-study.md) describes how to replace a game without affecting the data already collected.

If local agents are installed for the game and cannot play the new version, because the game's declarations changed, the host refuses the upload and names the agents. The dashboard offers to delete them and install the game; `parlando deploy` asks the same question, or deletes them without asking with `--delete-incompatible-agents`. Rebuild such agents against the new package and install them again afterwards.

## Removing games and agents

**Delete** on the **Games** page, or `parlando delete game GAME` and `parlando delete agent GAME AGENT`, removes a game with its agents, or a single agent. As with a replacement, the host refuses while an experiment of the game is testing or active or participants are connected, and ends unfinished sessions to which nobody is connected. Deleting a game keeps its research database, so that its experiments and data reappear if the game is installed again under the same ID. To delete the data as well, use `parlando delete game --data GAME`; this cannot be undone, so export and archive the data first.

## Uploading from other programs

Packages can also be uploaded with an HTTP request, for example from a continuous-integration system: `PUT /api/hosting/packages/{game_id}` with the package as the request body, `Content-Type: application/zip`, and a deployment credential in the `Authorization` header. See [Hosting REST API](../../reference/hosting-rest-api.md).
