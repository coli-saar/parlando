# Package a game

A package is the single file through which a game reaches a host. It contains the compiled rules, the built participant interface, and a manifest, and the host identifies it by a hash of its contents. This guide describes how packages are built, what they contain, and how versions and revisions identify them.

## Build the package

From the game project, run:

```sh
parlando build
```

The command compiles the rules into a WebAssembly component, builds the participant interface, and writes `dist/ID-VERSION.zip`, where `ID` and `VERSION` come from the project's `game.yaml`. The last line of the output is the absolute path of the file. With `--json`, the path is in `result.package`.

## Contents

![What a game package contains. The manifest describes the game, the WebAssembly component runs on the host, and the browser application runs in each participant's browser.](../../images/diagrams/package-anatomy.svg)

```text
dist/pantry-0.1.0.zip
  game.yaml          the packaged manifest
  game.wasm          the rules, as a WebAssembly component
  client/
    index.html       the participant interface
    assets/          its JavaScript, CSS, and other files
```

The packaged `game.yaml` differs from the project's `game.yaml`. The project manifest describes how to build the game: where the Python module or the Cargo crate is, where the interface project is, and which scenarios to run. The packaged manifest describes the finished artifact:

```yaml
id: pantry
name: Pantry
version: 0.1.0
component: game.wasm
client_dist: client
```

See [Game and agent manifests](../../reference/manifests.md) for all fields.

## Identity: ID, version, and revision

Three identifiers describe a package, and each answers a different question.

The **game ID** (`id`) identifies the game on a host. It appears in the dashboard URL and the participant URL, and the host keeps one research database per game ID. Replacing a package with one that has the same ID updates the game and keeps its experiments and data. The IDs `admin`, `api`, and `health` are reserved.

The **version** (`version`) is a human-readable label that you manage. Increase it whenever the rules or the participant experience change. Every session records the version it ran.

The **package revision** is computed by the host from every file path and every byte in the ZIP. Uploading the same file again yields the same revision, while any change, including a change to the interface alone, yields a new one. The upload response and the **Games** page report the revision. Record it with your study, because it identifies exactly what participants used.

The display name (`name`) is shown to participants and in the dashboard. Several games can share a name, since they are distinguished by ID.

## Verify the package

```sh
parlando check --package dist/pantry-0.1.0.zip
```

The check loads the package with the host's own loader and fails if the host would reject it. Check the exact file you intend to upload.

## Packages built by other means

A package does not have to come from `parlando build`. A host accepts any ZIP whose manifest names a WebAssembly component exporting the `game` world of `parlando:game@5.0.0` with no imports, and, optionally, a directory of browser files with an `index.html` that uses relative asset URLs. A package without `client_dist` can run only agent–agent sessions. The host limits an upload to 64 MiB, compressed and uncompressed. See [Write a game in another language](write-a-game-in-another-language.md) and the [component interface reference](../../reference/component-interface.md).

## Keep the packages you used

A host serves only the current package of each game. After an update, sessions recorded with an earlier package can still be inspected in the dashboard, but replay of a historical session requires the component that recorded it. Archive every ZIP that collected research data together with the data. See [Record provenance and archive a study](../data/provenance-and-archiving.md).
