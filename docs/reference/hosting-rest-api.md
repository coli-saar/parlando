# Hosting REST API

A Parlando host exposes a small HTTP interface for installing and deleting packages, which `parlando deploy` and the **Games** page of the dashboard use. It can also be called directly, for example from a continuous-integration job. This page describes it as of Parlando 0.8.0. All other `/api/` endpoints serve the dashboard and the participant client; they are not a stable interface and may change between releases.

## Authentication

Package uploads and deletions are authorized in one of two ways:

- with a **deployment credential** in the header `Authorization: Bearer TOKEN`. A deployment credential belongs to an administrator account and can only upload packages. It is issued by the sign-in flow below, which `parlando login` carries out and which stores the credential in the operating system's credential store;
- with the session cookie of a signed-in administrator, as the dashboard does.

Every upload is recorded in the host's audit log with the account that made it.

## Uploading a package

```text
PUT /api/hosting/packages/{game_id}
Content-Type: application/zip
Authorization: Bearer TOKEN

<the package archive>
```

Installs a game package, or an agent package for the game `game_id`. The game ID in the package must equal `game_id`. `PUT /api/hosting/packages` without a game ID does the same for the game named in the package; the dashboard uses it.

The host validates the archive, compiles the component, and installs it as the game's current build; the rules for when a build can replace a running one are described in [Update a game during a study](../guides/run/update-a-game-during-a-study.md). The response describes the installed package:

```json
{
  "game": "pantry",
  "name": "Pantry",
  "revision": "sha256:…",
  "component_sha256": "…",
  "version": "0.1.0"
}
```

An agent package additionally has `"agent": "AGENT_ID"`. Errors are returned with an HTTP status and a plain-text message, among them 400 for an invalid package or a mismatched game ID, 401 without valid credentials, 415 for a wrong content type, and 503 if too many uploads are in progress. A package that cannot replace the running build is refused with a message that names the reason.

If agents installed for the game cannot play the new game package, the upload is refused with status 409 and a JSON body that names them:

```json
{"error": "…", "incompatible_agents": ["pantry.literal_builder"]}
```

Repeating the upload with the query parameter `?delete_incompatible_agents=true` deletes those agents and installs the game.

Example with `curl`:

```sh
curl --fail-with-body -X PUT \
  -H "Authorization: Bearer $PARLANDO_DEPLOY_TOKEN" \
  -H "Content-Type: application/zip" \
  --data-binary @dist/pantry-0.1.0.zip \
  https://parlando.example.org/api/hosting/packages/pantry
```

`PARLANDO_DEPLOY_TOKEN` is not read by Parlando; it is the name under which a CI system might store the credential.

## Deleting a game or an agent

```text
DELETE /api/hosting/packages/{game_id}
DELETE /api/hosting/packages/{game_id}?data=true
DELETE /api/hosting/packages/{game_id}/agents/{agent_id}
```

The first form removes a game's package and its agents but keeps its research database; with `?data=true`, the research database is deleted as well. The third form removes one agent. Unfinished sessions to which nobody is connected are ended first. A game with an experiment open for testing or intake, or with connected participants, is refused with status 409.

## Command-line sign-in

`parlando login --server ORIGIN` obtains a deployment credential through three calls:

1. `POST /api/hosting/cli/start` returns `{"device": ..., "code": ..., "url": ...}`. The command opens `url` in the browser and displays `code`. It fails with 409 if the host has no administrator yet.
2. The administrator, signed in to the dashboard, confirms the code, which the dashboard sends to `POST /api/hosting/cli/approve` as `{"code": ...}`.
3. The command polls `POST /api/hosting/cli/exchange` with `{"device": ...}` and receives `{"token": ...}` once the code is approved.

## Health

`GET /health` returns `{"status": "ok"}` while the host is running.

`GET /e/GAME~EXPERIMENT/health` additionally checks the database. It returns `{"status": "ok", "storage": "read_write"}` with status 200 when the host can write to its database, and status 503 with `"status": "unavailable"` (or `"busy"` while another check is running) otherwise. Use it for a monitoring system that should notice a full disk or a locked database.
