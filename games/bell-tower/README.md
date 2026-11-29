# The Bell Tower

A cooperative game for two players. A bell tower stands on a foggy coast, and its bell has fallen silent. You and your partner start together on the ground floor with one rope. Climb the tower and ring the bell.

Nobody is assigned a role. The rope, a beam and your own bodies make up the mechanism, and the two of you decide who does what. You start together, and the plan you choose will separate you. Once apart, each of you sees different parts of the tower, so you have to describe your ideas to each other instead of pointing at things.

## Rules

| Element | Rule |
|---|---|
| **Rope** | One rope with a red end and a white end. Each end is held by a player, tied to a ring, tied to a load, or lying loose. The rope reaches only so far. |
| **Beam** | A rope thrown over a beam runs freely, and the heavier side goes down. If nothing weighs on the rising side, the rope runs off the beam. |
| **Grip** | If you hold an end while standing, it stays where it is. If you hang on it, your weight counts and you ride with it. |
| **Ring** | An end tied to a ring holds any weight. |
| **Weights** | Sandbag < player < crate < bell < two players. |
| **Throwing** | You can throw the coiled rope over a beam or throw an end to a partner you can see across a gap. |

Every chamber has a **Start this chamber over** action.

## Play

The game is played without reading. The scene shows everything you can see from where you stand, and places out of sight are hidden in fog. Hover over or focus an object to see a pictogram of what you can do with it, and click it to act. If an object offers several actions, a menu of pictograms opens. Clicking a place walks there. Outcomes play out as animation: the rope tightens, a player lifts an inch and sinks back, a knot slips off a post, the bell wheel creaks and settles.

The weights are not given as numbers. The sandbag, the players, the crate and the bell are drawn to scale, and only trying shows what lifts what. The plaque on the bell frame pictures a balance on which the bell outweighs one player holding the sandbag.

<details>
<summary>Walkthrough (spoilers)</summary>

1. **The hoist.** Throw the rope over the hatch beam. One player holds the white end and ties the sandbag to it. The other hangs on the red end. When the first player also hangs on, their weight plus the sandbag lifts the red side into the loft. The loft holds a crate that cannot be seen from below. Tie it to the red end and let go. The player below unties the sandbag, and the crate brings them up.
2. **The traverse.** Hoist one player under the far beam to the far gallery. That player pulls the rope up off the beam and ties one end to the iron ring. The other player climbs the stairs to the near gallery. The rope is thrown across the gap and tied round the near railing. Only someone on the far gallery can see which post has the ring on its outer face, and from that side the posts appear in reverse order. With both ends tied, cross hand over hand.
3. **The bell.** Hoist one player to the bell frame. There, a plaque shows that the bell outweighs one player with the sandbag. That player ties the raised end to the ring on the wheel rim. One player hanging on the other end, even with the sandbag, only turns the wheel a quarter. The player on the frame slides down, and both players hang on the same end.

</details>

## What each player perceives

Players never see each other's actions, only what the scene shows and what happens in it. Lasting changes (someone walks, grips, hangs, ties a knot that holds, a load rises or sinks) appear in the player's view, and the partner is notified of them because their view changes. Outcomes that leave no trace (the rope pulls taut, a haul lifts an inch, a knot slips off, a rung snaps, the wheel creaks, a walk fails) are sent as an observation to each player who can see where they happened. The bell ringing, moving on to the next chamber and starting a chamber over are heard by both. Every place in the tower is at least glimpsed from every other, so both players always perceive every action; what differs between them is what they can see of the loads and the railing.

## Build and test

You need Rust's `wasm32-unknown-unknown` target, `wasm-tools`, Python 3 and Node.js. Run the following from this directory:

```sh
cargo test
parlando test
./build.sh
parlando check --package dist/bell-tower-0.1.0.zip
```

`parlando test` replays `scenarios.yaml` against the compiled component. The scenarios run through each chamber's solution and include recovery steps. To regenerate the file after changing the rules, run `cargo test -- --ignored write_scenarios`.

To deploy, run `parlando login --server lab` and then `./deploy.sh --host lab`. Configure a **Human vs human** experiment. The default game configuration is `{}`. To skip ahead in a pilot, set `startChamber` to `2` or `3`.

## Play with the software partner

The game ships with a scripted partner policy, **Bell-tower partner** (`bell_tower.partner`), that can take either seat. It plays the way a cooperative person would, and it reads and writes ordinary chat.

- **It proposes who climbs.** On entering a chamber it suggests a split, for example "I'll be the counterweight with the sandbag, and you go up." If you say what you prefer ("pull me up", "you go up", "I'll be the counterweight"), or simply act it out by hanging on a bare end or tying on the sandbag, it adopts your choice.
- **It does its own part and asks for yours.** Each time it is its turn to decide, it works out the next step the chamber needs from what it can see. It takes the step if the step is its own, and otherwise asks you for it once, in plain words. It comments when something goes wrong, for example when the rope runs off the beam.
- **It shares what only it can see.** From the far gallery it tells you which railing post hides the ring, counted from your left. At the railing it understands a description such as "the lantern hook post more to the left" or "second gull from the right". It assumes you are using your own left and right unless you say "your left". If a knot slips, it tries the next post that fits your description.
- **It does not understand free conversation.** It recognizes role preferences, descriptions of posts, and questions such as "what now?". It ignores everything else.

In a live session, the partner pauses briefly before each action so that you can watch the scene change. Set its **Pacing** to **Instant** for headless runs.

`./build.sh` builds the partner archive `dist/agent-bell_tower.partner-1.0.0.zip` alongside the game, and `./deploy.sh` uploads both. In the dashboard, configure **Human vs agent** with **Bell-tower partner**. To watch two partners play each other headlessly, run:

```sh
parlando run agent-experiment.yaml --package dist/bell-tower-0.1.0.zip \
  --agent dist/agent-bell_tower.partner-1.0.0.zip
```

The results are written to `results/partner-pairs/`. Remove that directory before running again with a rebuilt partner.

## Change the tower

Chambers are data in [`src/chambers.rs`](src/chambers.rs). Each chamber defines its places, walks, gap, beam, fixtures and sight lines. The rope rules in [`src/tower.rs`](src/tower.rs) read only those tables. The browser scene in `client/` uses the same place names.
