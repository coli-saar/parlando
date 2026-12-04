# Getting started

This page takes you from installation to a played session in a few minutes. You will create Beacon Relay, the starter game that the `parlando` command generates. In Beacon Relay, two players take turns adding one or two ticks of charge to a beacon and must reach a target exactly. You will run a Parlando host on your own computer, play both roles in two browser windows, and look at the recorded session in the dashboard.

Beacon Relay is deliberately simple, so that the steps rather than the game are in focus. The [tutorial](tutorial/README.md) then builds a game with a real information asymmetry.

## Install the tools

Parlando's command-line tool, `parlando`, creates, tests, builds, and serves games. It is distributed as a Rust crate. The Rust starter game also needs the WebAssembly compilation target and `wasm-tools`, and the participant interface is built with Node.js.

1. Install Rust with [rustup](https://rustup.rs/).
2. Install [Node.js](https://nodejs.org/) 22 or later, which includes npm.
3. Install the Parlando tools:

   ```sh
   cargo install --locked parlando --bin parlando
   rustup target add wasm32-unknown-unknown
   cargo install --locked wasm-tools
   ```

4. Check the installation:

   ```sh
   parlando --version
   ```

   The command prints the installed version, for example `parlando 0.8.0`.

If you prefer to write games in Python, you also need Python 3.10 or later. The [tutorial](tutorial/README.md) uses Python and explains the additional setup.

## Create and build the game

Choose a directory in which a new `beacon` folder can be created, and run:

```sh
parlando new beacon --lang rust
cd beacon
parlando test
parlando build
```

`parlando new` creates a complete project: the game rules in `src/lib.rs`, the participant interface in `client/`, a test scenario in `scenarios.yaml`, and the manifest `game.yaml`. `parlando test` runs the unit tests and then plays the scenario through the compiled WebAssembly component. `parlando build` compiles the rules and the interface and writes the package to `dist/beacon-0.1.0.zip`. The last line of its output is the absolute path of the ZIP file.

```text
Tests finished for beacon.
Native tests: passed
Component scenarios passed: 1
```

## Start a host

A host stores packages, experiments, and dashboard accounts in its working directory. Create a separate directory for it next to the game project, and start the server there:

```sh
mkdir -p ../parlando-host
cd ../parlando-host
parlando serve
```

```text
Parlando deployment host listening on 127.0.0.1:8000
Store: /home/you/parlando-host
Administrator dashboard: http://localhost:8000/
```

Open `http://localhost:8000/` in your browser. On the first visit, the host asks you to create the administrator account. Choose a username and a password of at least 12 characters.

![The form for creating the first administrator account on a new host.](images/screenshots/admin-create-account.png)

The server keeps running in this terminal. Press Ctrl+C to stop it. When you start it again from the same directory, it reopens the same store.

## Deploy the game and start a preview

1. On the **Games** page, click the box labeled **Drop a game or agent ZIP here**, select `beacon/dist/beacon-0.1.0.zip`, and choose **Upload package**. The game appears in the list with its version and the first characters of its package revision.
2. Click the game ID `beacon` to open the game's dashboard.
3. Choose **New experiment**, enter `beacon-pilot`, and choose **Create experiment**. A new experiment pairs two people who communicate by typed chat.
4. Open **Start experiment** and choose **Start** next to **Local preview**. The experiment's status changes to **Testing**.

![The Start experiment menu with its two options, Local preview and Official intake.](images/screenshots/experiment-start-menu.png)

## Play both roles

The participant URL is `http://127.0.0.1:8000/e/beacon~beacon-pilot/`. **Copy URL** in the experiment header copies it.

1. Open the participant URL in two separate browser profiles, for example a normal window and a private window. Two tabs of the same profile would share one participant identity.
2. In the first window, choose **Enter waiting room**. The page shows a countdown and the connection state of both seats.
3. Enter the waiting room in the second window. The game starts in both windows.
4. Take turns with **Add one tick** and **Add two ticks** until the charge reaches the target, and send each other a message through the chat panel along the way.

![The Beacon Relay waiting room. One seat is connected, the other is still waiting, and a countdown shows how long the seat stays open.](images/screenshots/beacon-waiting-room.png)

## Inspect the session

Return to the game dashboard. The session appears in the **Sessions** list of `beacon-pilot`. Select it to see its state, both participants, and the session log, in which messages and actions appear in the order they happened. **Replay** opens the session as either player saw it. Because the session ran during testing, it is excluded from the research export.

Choose **Stop** in the experiment header when you are done.

## What you have done

You have used the complete Parlando workflow: you built a package, deployed it to a host, created an experiment, admitted two participants, and inspected the record. The same steps, with real participants and a host on a server, make up a study. The following commands cover the workflow:

| Task | Command |
| --- | --- |
| Create a game project | `parlando new NAME --lang rust` or `--lang python` |
| Run unit tests and component scenarios | `parlando test` |
| Build the package | `parlando build` |
| Validate a built package | `parlando check --package dist/NAME-VERSION.zip` |
| Start a host | `parlando serve` |
| Sign the command-line tool in to a host | `parlando login --server URL` |
| Upload a package from the command line | `parlando deploy --host URL dist/NAME-VERSION.zip` |

Every command accepts `--help`, and `--json` makes it print machine-readable output. See the [command-line reference](reference/cli.md).

## Next steps

- [The tutorial](tutorial/README.md) builds a game in which the players must talk to succeed, adds a practice agent, and analyzes the data.
- [How Parlando works](overview/how-parlando-works.md) explains the concepts behind what you have just seen.
