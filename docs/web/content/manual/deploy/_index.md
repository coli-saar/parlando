---
title: Deploy to a shared host
---

# Deploy to a shared host

A shared Parlando host serves one current WASM package per game. Each experiment controls its own participant intake. Use its game dashboard to create experiments and start or stop their individual runs. You can deploy games without restarting the host.

To run your own server from GitHub, follow [Deploy Parlando on Railway](railway/).

## Deploy from the dashboard

Ask your host administrator for the administrator site URL and an individual account. Build your game locally and sign in. Experimenter accounts can access the games and experiments on this host.

1. In **Games**, drop `dist/beacon-0.1.0.zip` onto the rectangle above the games table to upload it immediately. To choose a file manually, click the rectangle, select the ZIP, and confirm with **Upload package**. Parlando reads the game ID from the archive. The IDs `admin`, `api`, and `health` are reserved for host routes.
2. Open the **Beacon Relay** link to go to the Beacon Relay dashboard at `/beacon` on the administrator origin.
3. Choose **New experiment**, enter an ID such as `beacon-pilot`, and confirm with **Create experiment**. Configure the [study condition](../run/configuration/) in that dashboard.
4. Choose **Start experiment** and start **Local preview** to pilot. Open the participant URL in two independent browser profiles. Inspect the resulting sessions, then choose **Stop**. Use **Official intake** when the study is ready for participants.

## Update a deployed game

Stop testing, pause open intake, and let existing sessions finish. Drop the new ZIP onto the same rectangle in **Games** to upload it. Use the same game ID in the package manifest. Parlando replaces the package and keeps the game's research database. It rejects replacement while an experiment is running or has sessions still in progress.

After updating a game, select the existing experiment and start a local preview to check its configuration with the new build. Compatible settings can be used immediately with the same experiment ID and participant URL. If the updated game rejects a setting, edit the configuration while the experiment is inactive and save the corrected values. Each session records the game version it ran.

Keep the exact ZIP and its revision alongside the study records when you need to reproduce earlier results. The host serves the current package after an update.

## Delete games and agents

In **Games**, choose **Delete** beside a game to remove it and all of its agents from the host, or beside an agent to remove only that agent. Deleting a game keeps its research database on the host, so uploading a package with the same game ID later restores its participants and results. Tick **Also delete the game's research data** to remove the database as well; this cannot be undone. Parlando refuses deletion while the game has an experiment open for testing or intake, or participants still connected.

From the terminal, use the same host and credentials as `parlando deploy`:

```sh
parlando delete agent hotel hotel.porter
parlando delete game hotel          # keeps research data
parlando delete game hotel --data   # also deletes research data
```

Each command asks for confirmation. Pass `--yes` in scripts.

When you upload a game, the host rebuilds every installed agent against it. If an agent cannot run on the new game, for example because the game's action or observation layout changed, the upload is rejected and nothing is changed. The dashboard then lists the incompatible agents and offers to delete them and deploy the game. `parlando deploy` asks the same question in an interactive terminal. Pass `--delete-incompatible-agents` to answer yes in advance, which is the way to deploy from CI.

## Define host aliases

Create `~/.parlando/servers.yaml`. Give each server a name and set `default` to the alias you usually use.

```yaml
local: http://127.0.0.1:8000
lab: https://parlando.example.org
default: local
```

With this configuration, `parlando login` and `parlando deploy` target the local server. To deploy to the lab, run `parlando login --server lab` once and use `parlando deploy --host lab`. An explicit URL or alias overrides the default for that command.

## Deploy with the CLI

Sign in once per server with your dashboard account. For a local server, run:

```sh
parlando login --server http://127.0.0.1:8000
```

The CLI opens a link for this login request. Sign in to the dashboard and choose **Authorize CLI**. The link expires after five minutes. The terminal saves a persistent credential in macOS Keychain or Linux Secret Service. Linux requires `secret-tool` and an unlocked Secret Service. Use `--no-browser` to open the printed link yourself.

Both dashboard roles can deploy any game on the server, including its first version. Run these commands from a game project, using the same server URL for login and deployment.

```sh
parlando build
parlando deploy --host http://127.0.0.1:8000 dist/beacon-0.1.0.zip
```

Record the package revision printed by the command. For scripts, add `--json` and read `result.revision`. Changing the account password or disabling the account revokes its saved CLI credentials.


Use the game dashboard for experiment creation and study intake. Keep all credentials out of game files and prompts.


## Upload a local agent

Build the [agent ZIP](../build/packages/#build-an-agent-zip) and upload it
after the game ZIP. Stop the game's experiments and let active sessions
finish before uploading a policy. Use **Games** in the administrator
dashboard, or use the CLI after signing in to the same host.

```sh
parlando deploy --host "$PARLANDO_SERVER" \
  dist/agent-counterweight_hotel.porter-11.0.0.zip
```

The host installs the policy under its target game ID. On **Games**,
select the disclosure arrow beside the game name to see its installed agents. A dashboard
upload opens that list and highlights the uploaded agent. In the
game dashboard, open an inactive experiment's **Configuration**. Set
**Participant pairing** to **Human vs agent** and choose the uploaded policy in
**Agent factory**. Save the configuration and start a **Local preview** before
opening intake. Game and agent versions are independent. Game updates retain installed
agents and must pass their payload layout checks. Record both package revisions with the study.

## Upload through REST

Use `parlando deploy` for terminal and CI uploads. A custom client can send
`PUT /api/hosting/packages/{game_id}` with an account deployment credential in the bearer
authorization header. Set `Content-Type: application/zip` and send the ZIP bytes as the request body.
Add `?delete_incompatible_agents=true` to a game upload to delete installed agents that the new game cannot run; without it the host answers `409 Conflict` with a JSON body whose `incompatible_agents` lists them. `DELETE /api/hosting/packages/{game_id}` deletes a game (add `?data=true` for its research data) and `DELETE /api/hosting/packages/{game_id}/agents/{agent_id}` deletes one agent.
A game upload contains `game.yaml`, the game component, and its declared
browser assets. An agent upload contains `agent.yaml` and the policy component
for the same game ID. The host limits both the upload and the combined
uncompressed entries to 64 MiB. The response includes the package `revision`
and, for an agent upload, the agent's factory ID. Retrying with the same file
names and bytes returns the same revision.

For installation, accounts, networking, and backups, see [operate a shared host](host/).
