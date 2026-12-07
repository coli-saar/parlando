# Night Freight

Night Freight is a two-player Parlando dialogue game modelled on the TRAINS
corpus. Two dispatchers plan a day of freight movements on a five-station
railway and have to agree on **times**.

- **Routing** decides where each engine is and when: per engine a list of
  trips ("leave Corning at 01:00 for Dansville"). Routing knows the trip times,
  the closed tracks and how many cars an engine pulls.
- **Freight** decides what happens inside the stations and when: a list of jobs
  ("at 00:00 E1 couples a boxcar at Corning"). Freight knows the orders, the
  cars, the stock and the handling times.

Each keeps private notes of their own half. Neither can see the partner's
notes or facts, so the only way to line the hours up is to talk. When both press
*Run*, the game compiles the two halves into one plan, simulates the day and plays
it back as a film. Where the hours or the cargo did not fit, the film shows which
job found no engine, or which car was missing, and why.

All times are 24-hour clock times.

## The intro film

A session opens with a 29.5-second intro that follows one train, the engine that loads at
Corning, in two shots. First Freight's side: the engine rolls into the Corning yard and its
boxcars are loaded with oranges, sped up so that it fits. Then Routing's side: a cut to the
same engine leaving with the same two boxcars, running the line as a time-lapse and braking into Bath,
while the narration explains the two roles and the Run button and ends on the arrival.
The cut stands for the hours between. In the simulation this engine runs tail first and
pushes its cars; the intro draws it turned round (`faceForward` in `Timeline`, cars placed on the rails behind it) so that it
runs nose first with the cars behind it. The film comes to rest when it ends
(`client/web/src/replay/intro.ts`).
The narration is a bundled MP3 (`client/web/src/briefing/narration.mp3`, made from
`narration.json` by `client/web/scripts/make-narration.py`); without it the captions
run on a reading clock. When the browser blocks sound until a tap, the film waits
behind a large *Play the intro* button with *Skip intro* beside it. Each human player watches or skips it in their browser, once per
session, and then presses *Start planning*. The intro happens only in the
browser: the game and the partner see an ordinary planning phase from the start,
so the scripted Routing partner is not affected and needs no new build. Later
scenarios start without it.

The browser writes what the player did to the session's research log (Parlando
0.8.0 and later, `source: "client"`), one JSON entry per event:

| Entry | Meaning |
| --- | --- |
| `{"event":"intro_started","audio":"playing","muted":false}` | The intro began; `audio` is `playing`, `needs_tap` (the browser blocked sound until a tap) or `captions_only` (no narration file or it failed). |
| `{"event":"intro_audio_tapped"}` | The player pressed *Play the intro* after the browser blocked sound. |
| `{"event":"intro_ended","how":"skipped","progress":0.4,"elapsed_ms":8123}` | The intro ended; `how` is `skipped` or `finished`, `progress` the share of the narration reached. |

Each entry carries the player's role and the game time it reached the server.
Parlando records the game start when the session begins, so first planning
times include the intro; use `intro_ended` to measure from the end of the intro.
A host older than 0.8.0 answers these entries with an error message, so deploy
this game only to a host that runs 0.8.0 or later.

The narration is a recorded MP3 bundled with the client
(`client/web/src/briefing/narration.mp3`), rendered with ElevenLabs from
`client/web/src/briefing/narration.json`:

```sh
cd client/web && python3 scripts/make-narration.py --config ../../../../rust-server/config/<experiment>.yaml
```

The script reads the `tts` key and voice from the configuration (or
`ELEVENLABS_API_KEY` and `ELEVENLABS_VOICE_ID`). Without the MP3, or when the
browser refuses to play sound, the captions run on their own.

## How a plan runs

Both halves are written in whole hours and meet only on the clock.

- A **trip** leaves the engine's current station at an hour for a neighbouring
  station and arrives one trip time later. The next trip leaves from there, not
  before the engine has arrived. An engine with no trips stays where it is.
- A **job** is one op (couple, uncouple, load, process, deliver) done by one engine
  at one station, starting at one hour. It belongs to the stay of that engine at
  that station that contains the hour (the hour of departure still counts). A job
  whose engine is elsewhere then is reported as *unreached* and never runs.
- An engine leaves when Routing's departure hour has come **and** its work at the
  station is not still going on, so loading that is not finished delays the
  departure and the film shows the late departure. Freight's projection tells it
  the hour its last job at a station is done ("ready to leave").
- An op never starts before its hour. When it cannot be done (no empty boxcar
  attached, nothing in the yard) the engine leaves without it and the run reports
  the reason.
- `couple` and `uncouple` filter cars by load: `any` (the default; empty cars are
  taken first, then the lowest car number), `empty`, or loaded with a commodity.
  Cars left with `uncouple` stand in the station's yard, where any engine's later
  `couple` can take them (a hand-over).
- A missed order says what came closest: no loaded car reached the destination,
  one arrived after the deadline, one arrived but was never delivered, or the
  order was delivered late.

The exact fields, the view each role receives (including the projections that
drive the planning grids) and the event kinds are in
[`server/WIRE-FORMAT.md`](server/WIRE-FORMAT.md).

## Configuration

```json
{ "scenarios": ["tutorial", "corning-juice", "bath-bananas"], "freight_seat": "a", "max_runs": 6 }
```

All keys are optional. `freight_seat` chooses which Parlando seat plays Freight.
`max_runs` limits the joint runs per scenario.

## What each player perceives

Night Freight reports no separate observations. A player learns of the partner's
actions only through their own view, and the partner is told only when the view
changes:

- **Note edits are private.** The partner is not told and nothing in their view
  changes. The one exception is readiness: an edit withdraws the editor's *Ready*,
  and the partner sees that flag go off.
- **Readiness, replay and continue are public.**
- **The joint run, the end of a replay and the end of a scenario** reach both
  players, because the phase changes in both views.
- Each role's planning grid is a projection of that role's own notes computed from
  facts that role already holds, so it never discloses the partner's side.

## Scenarios

| Id | Content |
| --- | --- |
| `tutorial` | One engine, one order, one boxcar, all at Corning; couple, load and take the oranges to Dansville. Deliberately easy and quick: it teaches the screen, not the puzzle. |
| `corning-juice` | Oranges to Bath and a tanker of juice to Avon; the classic map. Two engines hand over a loaded boxcar at Corning. |
| `bath-bananas` | Bananas to Bath and Corning with a closed track, two-hour loading and a spare engine. |

Scenarios are YAML files in `server/scenarios/`, compiled into the component. Their
reference and naive plans are written as joint notes. Shipped scenarios carry no
disruptions (an engine failure, a closed track or a late order after a first
success); the machinery stays in the code and under test through the fixtures in
`server/scenarios/disruption-fixtures/` (`*-disrupted`).

## Build and test

```sh
cd server && cargo test            # unit, scenario and component-contract tests
./build.sh                         # writes dist/night-freight-v2-<version>.zip
```

`parlando test` (native tests plus the compiled component scenarios) and
`parlando check --package dist/night-freight-v2-<version>.zip` must use the CLI built from
this checkout, as `./build.sh` does (`cargo run --manifest-path ../../rust-server/Cargo.toml
--bin parlando -- test`); an older installed CLI rejects the component's game interface.

`scenarios.yaml` (the component scenarios for `parlando test`) and the JSON under
`server/examples/` are generated:

```sh
cd server && GENERATE_SCENARIOS=1 cargo test --test component_scenarios
cd server && GENERATE_EXAMPLES=1 cargo test --test wire_examples
```

## Play against the scripted Routing partner

`night_freight.partner` is a Rust agent in the game crate (`server/src/partner.rs`,
built with the `agent-component` feature, manifest `agent.yaml`). It plays Routing
against a human Freight and is deterministic: every reply is a fixed template. It never
proposes a plan: you say what you need and it either writes it into its notes or says
why it cannot. Give yourself the Freight seat (`freight_seat` `"a"`, the agent in seat B).

1. Build both packages and start a local host:

   ```sh
   cd games/night-freight
   ./build.sh                           # the game ZIP and the agent ZIP, pinned to each other
   parlando serve                       # prints the dashboard link
   parlando login --server http://127.0.0.1:8000
   ./deploy.sh --host http://127.0.0.1:8000
   ```

2. In the dashboard open **Night Freight**, create an experiment, set **Participant
   pairing** to **Human vs agent**, choose **Night Freight Routing partner** as the agent
   factory, and set the game configuration to `{ "freight_seat": "a" }`. Start a **Local
   preview** and open the participant link.

It understands typed or transcribed speech, with times in any spoken form ("14:00",
"fourteen hundred", "two pm", "at 6"):

| Say | It does |
| --- | --- |
| `I need an engine at Dansville by 14:00`, `bring E1 to Corning`, `E1 to Dansville then Corning` | picks the engine that arrives earliest, writes the trips with the departure hours that closed tracks or other trains force, and reads them back |
| `Can E2 be at Dansville by 4?` | answers yes or no without changing its notes; `do it` then commits |
| `E1 can leave Corning at 7`, `the cargo is ready at 7` | moves the departure of the trip leaving that station, or remembers the hour for the next trip from there |
| `how long from Corning to Dansville`, `how many cars can E1 pull`, `which tracks are closed`, `where is E1` | answers from Routing's briefing |
| `ready`, `wait`, `clear E1`, `undo`, `what's your plan`, `why did it fail` | control, read-back and an explanation of the last run |

When a goal cannot be met it says so and names the earliest alternative. It sets each
departure as early as the tracks allow; tell it when the cargo work is done. Its tests are
part of `cargo test` (`partner::tests`).
