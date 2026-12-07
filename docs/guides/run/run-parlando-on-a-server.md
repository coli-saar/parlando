# Run Parlando on a server

A **host** is one running `parlando serve` process together with its **store**, the directory in which it keeps installed packages, experiment databases, and dashboard accounts. During development, a host on your own computer is sufficient. Participants recruited over the internet need a host that is reachable under a public HTTPS address and that stays running for the duration of the study. This guide describes how to set up such a host, how to create accounts for the members of a research group, and how to keep the store safe.

One host serves any number of games and experiments. A research group typically runs one host and installs each study's game on it.

## Install the command

The host is the same `parlando` command that builds games. On a server, only the command itself is needed; games are built elsewhere and uploaded as packages.

```sh
cargo install --locked parlando --bin parlando
```

## Start the host

```sh
parlando serve --bind 127.0.0.1:8000 --store /srv/parlando \
  --public-url https://parlando.example.org --admin-url https://parlando.example.org
```

| Option | Meaning |
| --- | --- |
| `--bind` | The local address and port on which the host listens. Default `127.0.0.1:8000`. |
| `--store` | The store directory. Default: the current directory. |
| `--public-url` | The address under which participants reach the host. Parlando uses it to construct participant URLs, including the URL given to Prolific. |
| `--admin-url` | The address of the dashboard. It can also be set with the environment variable `PARLANDO_ADMIN_URL`. |
| `--wasm-metering` | `fuel` (default) limits the computation of every call into a game; `none` removes the limit for trusted games. |

Without `--public-url` and `--admin-url`, the host uses loopback addresses and prints the dashboard link when it starts. This is the configuration used in the [tutorial](../../tutorial/README.md).

On a public server, place the host behind a reverse proxy, such as nginx or Caddy, that terminates HTTPS and forwards requests to the bind address. The proxy must preserve the `Host` header and allow WebSocket upgrades, because the participant interface communicates with the host over WebSockets. HTTPS is not optional in practice: browsers grant microphone access only to secure pages, and Prolific requires an HTTPS study URL.

`GET /health` returns `{"status":"ok"}` when the host is running and can be used by a monitoring service.

### One address or two

The dashboard and the participant pages can be served under the same address or under different addresses. With the same address, the JavaScript of every installed game runs in the same browser origin as the dashboard. That is acceptable when everyone who installs games on the host is trusted. With a separate dashboard address, such as `admin.parlando.example.org`, a game's JavaScript cannot act on behalf of a signed-in experimenter. Pass the two addresses to `--public-url` and `--admin-url` and point both at the same host process.

Run exactly one host process per store. The host keeps active sessions and audio connections in memory, so it cannot be scaled to several processes behind a load balancer.

### Running on Railway

The repository contains a configuration for [Railway](https://railway.com), a hosting service that builds and runs the host from the GitHub repository. Create a Railway service connected to the repository, attach a volume at `/data` (the store is `/data/parlando`), and generate a public domain; Railway supplies the public address to Parlando automatically. Every push to the connected branch restarts the host with the new version, so schedule pushes between studies. The same domain serves the dashboard and the participant pages.

## Create the first administrator

Open the dashboard address immediately after the first start. On a new store, the page offers to create an administrator account. The first person to complete this form owns the host, so do this before the address becomes known. The password must be at least 12 bytes long. Once an account exists, the form does not appear again.

![The form for creating the first administrator account on a new host.](../../images/screenshots/admin-create-account.png)

## Accounts for the research group

An administrator creates further accounts under **Users** on the dashboard. There are two roles:

- **Administrators** manage accounts: they create them, reset passwords, and disable them. Resetting or disabling an account ends its dashboard sessions and revokes its command-line credentials.
- **Experimenters** install games and agents and create and run experiments.

Both roles have access to every game and experiment on the host. A host is therefore a unit of trust: researchers who must not see each other's data need separate hosts. **Audit history** on the **Users** page lists the recorded operations.

Each game dashboard also has a setting **Administrator IP ranges** under **Game settings**, which restricts dashboard access to the given network ranges.

## The store and backups

The store contains everything that a study produces: the installed packages, one SQLite database per game with all experiments and sessions, and the database of accounts and audit events. It is the authoritative research record; the [corpus export](../data/export-and-analyze-the-corpus.md) is derived from it.

Back up the whole store directory, and do so while the host is stopped, so that the databases are in a consistent state. Back up before every upgrade of Parlando and before deleting data. Restrict access to the store and its backups as you would to any other research data: it contains more than the export, including Prolific identifiers and consent records.

Parlando does not delete data automatically. Retention periods are the institution's decision; [Delete a participant's data](../data/delete-a-participants-data.md) describes the deletion that Parlando supports.

## Restarts

When the host stops, sessions that are waiting or running cannot continue. On the next start, Parlando records each such session as ended by a technical failure, and participants who return see the corresponding final screen. All experiments start with closed intake after a restart; reopen intake for the experiments that should continue. Plan restarts, including upgrades and Railway deployments, for times when no sessions are running.

## Speech and agent services

Speech experiments send audio to Speechmatics and receive synthesized speech from ElevenLabs. The host must be able to reach these services, and their API keys are entered per game under **Game settings**; see [Choose typed chat or speech](choose-typed-chat-or-speech.md). A remote agent on another machine must be reachable from the host, and the host must be told to allow it; see [Pair participants with an agent](pair-participants-with-an-agent.md).
