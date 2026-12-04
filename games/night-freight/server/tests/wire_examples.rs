//! Generates the example JSON documents quoted in `WIRE-FORMAT.md`.
//!
//! The examples are produced by driving the real game, so they cannot drift
//! from the implementation: without `GENERATE_EXAMPLES=1` this test fails if
//! the files in `server/examples/` differ from freshly generated output.
//!
//! ```sh
//! GENERATE_EXAMPLES=1 cargo test --test wire_examples
//! ```

use parlando_game_sdk::{Game, Role};
use parlando_night_freight::notes::{JointNotes, NoteEdit};
use parlando_night_freight::plan::{LoadFilter, Op};
use parlando_night_freight::scenario::builtin;
use parlando_night_freight::world::{CarKind, Commodity};
use parlando_night_freight::{Action, Analysis, Config, NightFreight};
use serde_json::{json, Value};

/// Applies an action that must be accepted.
fn act(game: &mut NightFreight, who: Role, action: Action) {
    game.step(who, action).unwrap_or_else(|r| panic!("rejected: {}", r.code()));
}

fn edit(game: &mut NightFreight, who: Role, edit: NoteEdit) {
    act(game, who, Action::Edit { edit });
}

fn new_game(scenarios: &[&str], seed: u64) -> NightFreight {
    NightFreight::init(
        Config { scenarios: Some(scenarios.iter().map(|s| s.to_string()).collect()), freight_seat: None, max_runs: None },
        seed,
    )
    .unwrap()
}

fn views(game: &NightFreight) -> [Value; 2] {
    [serde_json::to_value(game.view_a()).unwrap(), serde_json::to_value(game.view_b()).unwrap()]
}

fn trip(engine: &str, depart: u8, to: &str) -> NoteEdit {
    NoteEdit::AddTrip { engine: engine.into(), depart, to: to.into() }
}

fn job(engine: &str, station: &str, hour: u8, op: Op) -> NoteEdit {
    NoteEdit::AddJob { engine: engine.into(), station: station.into(), hour, op }
}

/// Both roles write their half of `notes` (Freight is seat A) and declare ready.
fn drive(g: &mut NightFreight, notes: &JointNotes) {
    for j in &notes.freight.jobs {
        edit(g, Role::A, job(&j.engine, &j.station, j.hour, j.op.clone()));
    }
    for (engine, trips) in &notes.routing.engines {
        for t in trips {
            edit(g, Role::B, trip(engine, t.depart, &t.to));
        }
    }
    for who in [Role::A, Role::B] {
        act(g, who, Action::SetReady { ready: true });
    }
}

/// All example documents by file name.
fn documents() -> Vec<(&'static str, Value)> {
    let mut docs: Vec<(&'static str, Value)> = vec![];

    // Tutorial, planning, with a few notes written.
    let mut g = new_game(&["tutorial"], 1);
    edit(&mut g, Role::A, job("E1", "corning", 0, Op::Couple { kind: CarKind::Boxcar, load: LoadFilter::Any, count: 1 }));
    edit(&mut g, Role::A, job("E1", "corning", 0, Op::Load { commodity: Commodity::Oranges, count: 1 }));
    edit(&mut g, Role::A, job("E1", "dansville", 2, Op::Deliver { order: "O1".into() }));
    edit(&mut g, Role::B, trip("E1", 1, "dansville"));
    act(&mut g, Role::A, Action::SetReady { ready: true });
    let [freight, routing] = views(&g);
    docs.push(("view-freight-planning.json", freight));
    docs.push(("view-routing-planning.json", routing));
    let analysis = |g: &NightFreight| serde_json::to_value(g.metadata().unwrap()).unwrap();

    // A failed run: Routing's trip is moved to leave too late for Freight's delivery.
    edit(&mut g, Role::B, NoteEdit::SetTripDepart { engine: "E1".into(), index: 0, depart: 3 });
    docs.push(("analysis-edit.json", analysis(&g)));
    act(&mut g, Role::B, Action::SetReady { ready: true });
    docs.push(("analysis-run.json", analysis(&g)));
    let [freight, routing] = views(&g);
    docs.push(("view-freight-after-run.json", freight));
    docs.push(("view-routing-after-run.json", routing));

    // A successful run, the scenario's end, and the completion of a finished session.
    let sc = builtin("tutorial").unwrap();
    let mut g = new_game(&["tutorial"], 1);
    drive(&mut g, &sc.reference_plan);
    for who in [Role::A, Role::B] {
        act(&mut g, who, Action::ReplayFinished);
    }
    let [freight, _] = views(&g);
    docs.push(("view-freight-scenario-done.json", freight));
    for who in [Role::A, Role::B] {
        act(&mut g, who, Action::Continue);
    }
    docs.push(("completion.json", serde_json::to_value(g.completion().unwrap()).unwrap()));

    // Act two after a disruption (engine failure, details to Routing only), on the
    // fixture that keeps its disruption candidates.
    let sc = builtin("corning-juice-disrupted").unwrap();
    let seed = (0..64)
        .find(|&seed| {
            let mut g = new_game(&["corning-juice-disrupted"], seed);
            drive(&mut g, &sc.reference_plan);
            matches!(g.metadata(), Some(Analysis::Run { disruption: Some(id), .. }) if id == "e2-fails")
        })
        .unwrap();
    let mut g = new_game(&["corning-juice-disrupted"], seed);
    drive(&mut g, &sc.reference_plan);
    let [freight, routing] = views(&g);
    docs.push(("view-freight-interrupted-replay.json", freight));
    docs.push(("view-routing-interrupted-replay.json", routing));
    for who in [Role::A, Role::B] {
        act(&mut g, who, Action::ReplayFinished);
    }
    let [freight, routing] = views(&g);
    docs.push(("view-freight-act2.json", freight));
    docs.push(("view-routing-act2.json", routing));

    // A larger Freight plan to show the projection's cars and warnings: the corning-juice reference.
    let sc = builtin("corning-juice").unwrap();
    let mut g = new_game(&["corning-juice"], 1);
    for j in &sc.reference_plan.freight.jobs {
        edit(&mut g, Role::A, job(&j.engine, &j.station, j.hour, j.op.clone()));
    }
    // One job that cannot work: loading where nothing is stocked.
    edit(&mut g, Role::A, job("E3", "bath", 6, Op::Load { commodity: Commodity::Oranges, count: 1 }));
    for (engine, trips) in &sc.reference_plan.routing.engines {
        for t in trips {
            edit(&mut g, Role::B, trip(engine, t.depart, &t.to));
        }
    }
    let [freight, routing] = views(&g);
    docs.push(("view-freight-juice-plan.json", freight));
    docs.push(("view-routing-juice-plan.json", routing));

    // The film of the browser's intro: the corning-juice reference plan, run once with a
    // one-run budget so that no disruption cuts it (see client/web/src/briefing/Intro.tsx).
    let mut g = NightFreight::init(
        Config { scenarios: Some(vec!["corning-juice".into()]), freight_seat: None, max_runs: Some(1) },
        1,
    )
    .unwrap();
    drive(&mut g, &sc.reference_plan);
    let run = g.view_a().last_run.expect("the reference plan runs");
    assert!(run.success, "the intro film shows a successful night");
    docs.push(("intro-run.json", serde_json::to_value(run).unwrap()));

    // Action payloads.
    docs.push((
        "actions.json",
        json!({
            "edit_add_trip": Action::Edit { edit: trip("E1", 1, "dansville") },
            "edit_set_trip_depart": Action::Edit { edit: NoteEdit::SetTripDepart { engine: "E1".into(), index: 0, depart: 5 } },
            "edit_truncate_trips": Action::Edit { edit: NoteEdit::TruncateTrips { engine: "E1".into(), from: 1 } },
            "edit_add_job_couple": Action::Edit { edit: job("E1", "dansville", 3, Op::Couple { kind: CarKind::Boxcar, load: LoadFilter::Any, count: 2 }) },
            "edit_add_job_uncouple_loaded": Action::Edit { edit: job("E1", "corning", 5, Op::Uncouple { kind: CarKind::Boxcar, load: LoadFilter::Loaded { commodity: Commodity::Oranges }, count: 1 }) },
            "edit_add_job_load": Action::Edit { edit: job("E1", "corning", 4, Op::Load { commodity: Commodity::Oranges, count: 2 }) },
            "edit_add_job_process": Action::Edit { edit: job("E2", "elmira", 7, Op::Process { count: 1 }) },
            "edit_add_job_deliver": Action::Edit { edit: job("E1", "bath", 7, Op::Deliver { order: "O1".into() }) },
            "edit_remove_job": Action::Edit { edit: NoteEdit::RemoveJob { index: 0 } },
            "set_ready": Action::SetReady { ready: true },
            "replay_finished": Action::ReplayFinished,
            "continue": Action::Continue,
        }),
    ));
    docs
}

/// Regenerates the examples with `GENERATE_EXAMPLES=1`, otherwise checks them.
#[test]
fn wire_examples_are_current() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let generate = std::env::var_os("GENERATE_EXAMPLES").is_some();
    if generate {
        std::fs::create_dir_all(&dir).unwrap();
    }
    for (name, value) in documents() {
        let text = serde_json::to_string_pretty(&value).unwrap() + "\n";
        let path = dir.join(name);
        if generate {
            std::fs::write(&path, &text).unwrap();
        } else {
            let have = std::fs::read_to_string(&path).unwrap_or_default();
            assert!(have == text, "{name} is stale: run GENERATE_EXAMPLES=1 cargo test --test wire_examples");
        }
    }
}
