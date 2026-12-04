# Upgrade Parlando

Parlando consists of the `parlando` command, which also runs the host, and the SDKs and client library with which games and agents are built. They are released together under one version number. An upgrade therefore has two parts: upgrading the host and rebuilding the games and agents installed on it. This guide describes both and the precautions that protect the data already collected.

The notes for each release, including the changes that require action, are in the [version upgrade notes](../../upgrading/README.md) and in the repository's `CHANGELOG.md`.

## Database schema upgrades

Each release of Parlando expects its databases to have a particular **schema version**; Parlando 0.8.0 uses version 18. When the host starts, it checks every database it will open: the standalone server's database and, on a deployment host, each game's research database at `STORE/games/GAME/game.sqlite`. An older database is upgraded automatically:

1. Parlando writes a consistent backup beside the database, named for example `game.schema17-backup-20261204T081500Z.sqlite`.
2. It applies one upgrade step per schema version, each in its own transaction, so that an interrupted upgrade resumes from the last completed step at the next start.
3. It checks the result with SQLite's integrity and foreign-key checks.

The host listens while it upgrades. Until every database is current, the root URL shows a progress bar, `/health` reports success so that a hosting platform does not restart the host, and every other address, including the sign-in page and the participant pages, answers `503 Service Unavailable`. Nobody can sign in or take part until the upgrade has finished.

On a deployment host, a game whose database cannot be upgraded stays offline, and the dashboard shows the reason; the other games start normally. Parlando never modifies a database that was written by a newer release, or one older than the oldest version that the release can upgrade (schema 17 for 0.8.0); such a database is reported as an error. The backup is the way back: to return to the previous release, stop the host and restore the backup file in place of the database. Parlando does not delete backups, and each one temporarily doubles the space that its database occupies.

## Upgrading a host

1. **Choose the time.** Pause intake on all experiments and wait until no sessions are running. A restart ends sessions in progress as technical failures.
2. **Stop the host and back up the store.** Copy the whole store directory while the host is stopped. The backup is the only way back if the upgrade fails.
3. **Make sure there is disk space** for one backup of every database; the host writes them when it starts.
4. **Install the new version** with `cargo install --locked parlando --bin parlando`, or, on Railway, by deploying the new commit.
5. **Start the host** with the same options as before. If the databases need an upgrade, wait until the progress bar at the root URL has finished, then sign in to the dashboard.
6. **Check the Games page.** A game whose package cannot be loaded by the new version is marked with a warning that shows the error. Participants see such a game as temporarily unavailable; its experiments and data are retained, but its installed agents are removed and must be rebuilt and reinstalled after the game.
7. **Rebuild and reinstall the games and agents** that need it (see below).
8. **Start a local preview** of each experiment that is to continue, play one session, and then reopen intake.

## Rebuilding games and agents

A game package contains a WebAssembly component built with the game SDK and a participant interface built with the client library. A new release may change the interface between the host and the component, or the protocol between the host and the browser. In that case, the existing packages no longer load, and each game must be rebuilt with the SDK and client library of the new release:

1. Update the versions in the game project: the Python SDK or the Rust crate, and `@coli-saar/parlando-client` in the interface's `package.json`. The upgrade notes name the versions.
2. Make the source changes that the upgrade notes describe.
3. Run `parlando test` and `parlando build`, and install the package.
4. Rebuild local agents against the new game package with `parlando agent set-game` and `parlando build`, and install them after the game.

Remote agents use the remote-agent protocol, whose version is part of the protocol's name (`parlando_agent_v6` in 0.8). If a release changes it, update the `parlando-remote-agent` package of each agent.

Increase the game's version when you rebuild it, so that sessions before and after the upgrade can be told apart in the export, even if the game's rules did not change.

## Reproducing earlier results

The host keeps only the current packages. To be able to replay or rerun sessions collected with an earlier release, keep the earlier packages, the version of Parlando with which they were built, and a backup of the store from before the upgrade. [Record provenance and archive a study](../data/provenance-and-archiving.md) describes what to keep.
