//! Game-level tests: phases, actions, views, information boundaries, scoring,
//! analysis metadata and checkpoint recovery.

use parlando_game_sdk::{Game, Role};
use parlando_night_freight::disruption::Announcement;
use parlando_night_freight::notes::{Job, JointNotes, NoteEdit};
use parlando_night_freight::plan::{LoadFilter, Op};
use parlando_night_freight::scenario::builtin;
use parlando_night_freight::sim::EventKind;
use parlando_night_freight::world::CarKind;
use parlando_night_freight::{Action, Analysis, Config, NightFreight, Phase, RoleNotes, Seat, View};
use serde_json::Value;

/// Freight is seat A and Routing seat B in these tests.
const FREIGHT: Role = Role::A;
const ROUTING: Role = Role::B;

/// A session driver that can restore the game from a checkpoint after every
/// accepted action and checks the restored views are identical.
struct Driver {
    game: NightFreight,
    restore: bool,
}

impl Driver {
    fn new(scenarios: &[&str], seed: u64, max_runs: Option<u8>, restore: bool) -> Self {
        let config = Config {
            scenarios: Some(scenarios.iter().map(|s| s.to_string()).collect()),
            freight_seat: None,
            max_runs,
        };
        Self {
            game: NightFreight::init(config, seed).unwrap(),
            restore,
        }
    }

    /// Applies an action; returns the rejection code on failure.
    fn act(&mut self, who: Role, action: Action) -> Result<(), String> {
        let before = (view_json(&self.game, Role::A), view_json(&self.game, Role::B));
        match self.game.step(who, action) {
            Err(r) => {
                let after = (view_json(&self.game, Role::A), view_json(&self.game, Role::B));
                assert_eq!(before, after, "a rejection must not change the views");
                Err(r.code().to_string())
            }
            Ok(observed) => {
                assert!(observed.a.is_none() && observed.b.is_none(), "Night Freight reports no observations");
                if self.restore {
                    let seen = (view_json(&self.game, Role::A), view_json(&self.game, Role::B));
                    let done = self.game.completion().map(|c| serde_json::to_value(c).unwrap());
                    let bytes = self.game.checkpoint().expect("checkpoint");
                    self.game = NightFreight::restore(&bytes).expect("restore");
                    let again = (view_json(&self.game, Role::A), view_json(&self.game, Role::B));
                    assert_eq!(seen, again, "restored views differ");
                    assert_eq!(done, self.game.completion().map(|c| serde_json::to_value(c).unwrap()));
                }
                Ok(())
            }
        }
    }

    fn edit(&mut self, who: Role, edit: NoteEdit) {
        self.act(who, Action::Edit { edit }).unwrap_or_else(|c| panic!("edit rejected: {c}"));
    }

    fn ready(&mut self, who: Role, ready: bool) -> Result<(), String> {
        self.act(who, Action::SetReady { ready })
    }

    fn view(&self, who: Role) -> View {
        if who == Role::A {
            self.game.view_a()
        } else {
            self.game.view_b()
        }
    }

    fn json(&self, who: Role) -> Value {
        view_json(&self.game, who)
    }

    /// Rewrites a role's own half of the notes to equal `target`.
    fn write_notes(&mut self, who: Role, target: &JointNotes) {
        match self.view(who).notes {
            RoleNotes::Freight { jobs, .. } => {
                for _ in 0..jobs.len() {
                    self.edit(who, NoteEdit::RemoveJob { index: 0 });
                }
                for job in &target.freight.jobs {
                    self.edit(
                        who,
                        NoteEdit::AddJob { engine: job.engine.clone(), station: job.station.clone(), hour: job.hour, op: job.op.clone() },
                    );
                }
            }
            RoleNotes::Routing { engines, .. } => {
                for (engine, trips) in &engines {
                    if !trips.is_empty() {
                        self.edit(who, NoteEdit::TruncateTrips { engine: engine.clone(), from: 0 });
                    }
                }
                for (engine, trips) in &target.routing.engines {
                    for trip in trips {
                        self.edit(who, NoteEdit::AddTrip { engine: engine.clone(), depart: trip.depart, to: trip.to.clone() });
                    }
                }
            }
        }
    }

    /// Both roles write their half of `notes` and declare ready.
    fn run_plan(&mut self, notes: &JointNotes) {
        self.write_notes(FREIGHT, notes);
        self.write_notes(ROUTING, notes);
        self.ready(FREIGHT, true).unwrap();
        self.ready(ROUTING, true).unwrap();
    }

    fn finish_replay(&mut self) {
        self.act(FREIGHT, Action::ReplayFinished).unwrap();
        self.act(ROUTING, Action::ReplayFinished).unwrap();
    }

    fn proceed(&mut self) {
        self.act(FREIGHT, Action::Continue).unwrap();
        self.act(ROUTING, Action::Continue).unwrap();
    }
}

fn view_json(game: &NightFreight, who: Role) -> Value {
    let view = if who == Role::A { game.view_a() } else { game.view_b() };
    serde_json::to_value(view).unwrap()
}

/// The jobs in a Freight view.
fn jobs_of(view: &View) -> Vec<Job> {
    match &view.notes {
        RoleNotes::Freight { jobs, .. } => jobs.clone(),
        RoleNotes::Routing { .. } => panic!("not Freight's view"),
    }
}

/// The reference notes with Routing holding the engine at Corning until hour
/// 6 (the tutorial day ends at 7), which only Routing's notes say: Freight's delivery at hour 2 finds no
/// engine at Dansville.
fn late_routing_notes(sc: &parlando_night_freight::scenario::Scenario) -> JointNotes {
    let mut late = sc.reference_plan.clone();
    late.routing.engines.get_mut("E1").unwrap()[0].depart = 6;
    late
}

fn tutorial() -> Driver {
    Driver::new(&["tutorial"], 1, None, false)
}

fn add_trip(engine: &str, depart: u8, to: &str) -> NoteEdit {
    NoteEdit::AddTrip { engine: engine.into(), depart, to: to.into() }
}

fn add_job(engine: &str, station: &str, hour: u8, op: Op) -> NoteEdit {
    NoteEdit::AddJob { engine: engine.into(), station: station.into(), hour, op }
}

fn couple(kind: CarKind, count: u8) -> Op {
    Op::Couple { kind, load: LoadFilter::Any, count }
}

/// Every action is rejected with `wrong_phase` outside its phase.
#[test]
fn actions_are_rejected_outside_their_phase() {
    let sc = builtin("tutorial").unwrap();
    let edit = Action::Edit { edit: NoteEdit::RemoveJob { index: 0 } };
    let all = [edit, Action::SetReady { ready: true }, Action::ReplayFinished, Action::Continue];
    let assert_only = |d: &mut Driver, allowed: &[usize]| {
        for (i, a) in all.iter().enumerate() {
            if allowed.contains(&i) {
                continue;
            }
            for who in [FREIGHT, ROUTING] {
                assert_eq!(d.act(who, a.clone()), Err("wrong_phase".into()), "action {i}");
            }
        }
    };
    let mut d = tutorial();
    assert_eq!(d.view(FREIGHT).phase, Phase::Planning);
    assert_only(&mut d, &[0, 1]);
    d.run_plan(&sc.naive_plan);
    assert_eq!(d.view(FREIGHT).phase, Phase::Replaying);
    assert_only(&mut d, &[2]);
    d.finish_replay();
    assert_eq!(d.view(FREIGHT).phase, Phase::Planning);
    d.run_plan(&sc.reference_plan);
    d.finish_replay();
    assert_eq!(d.view(FREIGHT).phase, Phase::ScenarioDone);
    assert_only(&mut d, &[3]);
    d.proceed();
    assert_eq!(d.view(FREIGHT).phase, Phase::Finished);
    assert!(d.game.completion().is_some());
    assert_only(&mut d, &[]);
}

/// Edits withdraw readiness; a run starts only when both are ready; repeating
/// an action is a `no_change`.
#[test]
fn readiness_rules() {
    let mut d = tutorial();
    d.ready(FREIGHT, true).unwrap();
    assert!(d.view(FREIGHT).ready.me && d.view(ROUTING).ready.partner);
    assert_eq!(d.ready(FREIGHT, true), Err("no_change".into()));
    assert_eq!(d.view(FREIGHT).phase, Phase::Planning, "one ready player does not start a run");
    // The partner's edit does not withdraw my readiness; my own edit does.
    d.edit(ROUTING, add_trip("E1", 1, "dansville"));
    assert!(d.view(FREIGHT).ready.me);
    d.edit(FREIGHT, add_job("E1", "corning", 0, couple(CarKind::Boxcar, 1)));
    assert!(!d.view(FREIGHT).ready.me);
    assert!(!d.view(ROUTING).ready.partner);
    d.ready(FREIGHT, true).unwrap();
    d.ready(FREIGHT, false).unwrap();
    d.ready(ROUTING, true).unwrap();
    assert_eq!(d.view(FREIGHT).phase, Phase::Planning);
    d.ready(FREIGHT, true).unwrap();
    assert_eq!(d.view(FREIGHT).phase, Phase::Replaying);
    assert_eq!(d.view(FREIGHT).runs_used, 1);
    // Replay and continue are once per role.
    d.act(FREIGHT, Action::ReplayFinished).unwrap();
    assert_eq!(d.act(FREIGHT, Action::ReplayFinished), Err("no_change".into()));
    assert!(d.view(FREIGHT).replay_finished.me && d.view(ROUTING).replay_finished.partner);
}

/// Edits are validated against shared facts and the editor's own, reject with
/// stable codes, and each role can edit only its own half.
#[test]
fn edit_rejections_do_not_reveal_private_facts() {
    let mut d = tutorial();
    let reject = |d: &mut Driver, who, edit| d.act(who, Action::Edit { edit });
    // Routing's trips follow the track and the clock.
    assert_eq!(reject(&mut d, ROUTING, add_trip("E1", 0, "avon")), Err("not_adjacent".into()));
    assert_eq!(reject(&mut d, ROUTING, add_trip("E9", 0, "dansville")), Err("unknown_engine".into()));
    assert_eq!(reject(&mut d, ROUTING, add_trip("E1", 0, "nowhere")), Err("unknown_station".into()));
    assert_eq!(reject(&mut d, ROUTING, add_trip("E1", 25, "dansville")), Err("invalid_hour".into()));
    assert_eq!(reject(&mut d, ROUTING, add_trip("E1", 1, "dansville")), Ok(()));
    // E1 reaches Dansville at 2: leaving at 1 again is before it arrives.
    assert_eq!(reject(&mut d, ROUTING, add_trip("E1", 1, "corning")), Err("before_arrival".into()));
    assert_eq!(reject(&mut d, ROUTING, add_trip("E1", 2, "corning")), Ok(()));
    assert_eq!(
        reject(&mut d, ROUTING, NoteEdit::SetTripDepart { engine: "E1".into(), index: 0, depart: 2 }),
        Err("overlaps_next_trip".into())
    );
    assert_eq!(
        reject(&mut d, ROUTING, NoteEdit::SetTripDepart { engine: "E1".into(), index: 0, depart: 1 }),
        Err("no_change".into())
    );
    assert_eq!(reject(&mut d, ROUTING, NoteEdit::TruncateTrips { engine: "E1".into(), from: 5 }), Err("index_out_of_range".into()));
    // Freight's jobs may name any station and hour; orders are known to Freight.
    assert_eq!(reject(&mut d, FREIGHT, add_job("E1", "avon", 3, couple(CarKind::Boxcar, 1))), Ok(()));
    assert_eq!(
        reject(&mut d, FREIGHT, add_job("E1", "avon", 3, Op::Deliver { order: "O7".into() })),
        Err("unknown_order".into())
    );
    assert_eq!(reject(&mut d, FREIGHT, add_job("E1", "avon", 3, couple(CarKind::Boxcar, 0))), Err("invalid_count".into()));
    assert_eq!(
        reject(
            &mut d,
            FREIGHT,
            add_job("E1", "avon", 3, Op::Couple { kind: CarKind::Tanker, load: LoadFilter::Loaded { commodity: parlando_night_freight::world::Commodity::Oranges }, count: 1 })
        ),
        Err("incompatible_load".into())
    );
    assert_eq!(reject(&mut d, FREIGHT, add_job("E1", "avon", 30, couple(CarKind::Boxcar, 1))), Err("invalid_hour".into()));
    assert_eq!(reject(&mut d, FREIGHT, NoteEdit::RemoveJob { index: 9 }), Err("index_out_of_range".into()));
    // Coupling a car that is not there is accepted: it fails only in the run.
    assert_eq!(reject(&mut d, FREIGHT, add_job("E1", "avon", 3, couple(CarKind::Tanker, 9))), Ok(()));
    // Each role edits only its own half.
    assert_eq!(reject(&mut d, FREIGHT, add_trip("E1", 5, "corning")), Err("not_your_notes".into()));
    assert_eq!(reject(&mut d, ROUTING, NoteEdit::RemoveJob { index: 0 }), Err("not_your_notes".into()));
}

/// A failed run returns to planning with notes intact; the run budget ends the scenario.
#[test]
fn failed_runs_and_the_run_budget() {
    let sc = builtin("tutorial").unwrap();
    let mut d = Driver::new(&["tutorial"], 1, Some(2), false);
    d.run_plan(&sc.naive_plan);
    let run = d.view(FREIGHT).last_run.unwrap();
    assert!(!run.success && run.interrupted_at.is_none());
    assert_eq!(run.number, 1);
    assert!(run.orders.iter().all(|o| !o.met));
    d.finish_replay();
    let v = d.view(FREIGHT);
    assert_eq!(v.phase, Phase::Planning);
    assert!(!v.ready.me && !v.ready.partner);
    assert_eq!(jobs_of(&v), sc.naive_plan.freight.jobs, "notes stay intact");
    assert!(v.last_run.is_some(), "the outcome is restorable");
    d.ready(FREIGHT, true).unwrap();
    d.ready(ROUTING, true).unwrap();
    d.finish_replay();
    // Budget used up: scenario over with zero orders met.
    let v = d.view(FREIGHT);
    assert_eq!(v.phase, Phase::ScenarioDone);
    let score = &v.scores[0];
    assert_eq!((score.orders_met, score.orders_total, score.runs_used, score.replanned), (0, 1, 2, false));
}

/// Hours that do not fit show as a job without an engine, in a trace both roles share.
#[test]
fn a_mismatch_of_hours_is_reported_by_the_run() {
    let sc = builtin("tutorial").unwrap();
    let mut d = tutorial();
    // Freight delivers at Dansville at 02:00; Routing holds the engine until 06:00.
    d.write_notes(FREIGHT, &sc.reference_plan);
    d.write_notes(ROUTING, &late_routing_notes(&sc));
    d.ready(FREIGHT, true).unwrap();
    d.ready(ROUTING, true).unwrap();
    let f = d.view(FREIGHT).last_run.unwrap();
    let r = d.view(ROUTING).last_run.unwrap();
    assert!(!f.success);
    assert!(f.actual.events.iter().any(|e| e.hour == 0
        && matches!(&e.kind, EventKind::OpUnreached { engine, station, hour: 2, index: 2, .. } if engine == "E1" && station == "dansville")));
    assert_eq!(f.actual, r.actual, "the real trace is shared");
}

/// The tutorial: a successful run ends the scenario without a disruption.
#[test]
fn tutorial_completes_without_disruption() {
    let sc = builtin("tutorial").unwrap();
    let mut d = tutorial();
    d.run_plan(&sc.reference_plan);
    let run = d.view(ROUTING).last_run.unwrap();
    assert!(run.success && run.interrupted_at.is_none());
    d.finish_replay();
    assert_eq!(d.view(FREIGHT).phase, Phase::ScenarioDone);
    d.proceed();
    let done = serde_json::to_value(d.game.completion().unwrap()).unwrap();
    assert_eq!(
        done["scores"][0],
        serde_json::json!({"scenario": "tutorial", "orders_met": 1, "orders_total": 1, "runs_used": 1, "replanned": false})
    );
}

/// The disruption story on the fixture that keeps its candidates: a successful
/// run is interrupted, act two starts from the cut world with empty notes and
/// one-sided announcements, and a restored session behaves identically.
/// (The recorded recoveries are executable plans, exercised in `disruption.rs`.)
fn play_disruption(seed: u64, restore: bool) -> (Value, String) {
    let sc = builtin("corning-juice-disrupted").unwrap();
    let mut d = Driver::new(&["corning-juice-disrupted"], seed, Some(2), restore);
    d.run_plan(&sc.reference_plan);
    let candidate = match d.game.metadata() {
        Some(Analysis::Run { disruption: Some(id), interrupted_at: Some(_), number: 1, .. }) => id.clone(),
        other if restore => {
            assert!(other.is_none(), "after a restore the metadata is empty by design");
            String::new()
        }
        other => panic!("unexpected analysis {other:?}"),
    };
    let run = d.view(FREIGHT).last_run.clone().unwrap();
    let h = run.interrupted_at.expect("the successful reference run is interrupted");
    assert!(!run.success);
    // The film is cut: no event after the disruption hour.
    assert!(run.actual.events.iter().all(|e| e.hour <= h));
    assert!(matches!(run.actual.events.last().unwrap().kind, EventKind::Disrupted { .. }));
    assert!(!run.actual.events.iter().any(|e| matches!(&e.kind, EventKind::OrderMet { order } if order == "O2")));
    d.finish_replay();

    // Act two: the cut world, empty notes and one-sided announcements.
    let (f, r) = (d.view(FREIGHT), d.view(ROUTING));
    assert_eq!((f.act, f.phase, f.map.start_hour), (2, Phase::Planning, h));
    assert!(jobs_of(&f).is_empty());
    assert!(matches!(&r.notes, RoleNotes::Routing { engines, .. } if engines.values().all(|t| t.is_empty())));
    assert_eq!(f.runs_used, 1);
    let (fa, ra) = match (&f.briefing, &r.briefing) {
        (parlando_night_freight::Briefing::Freight { announcement: fa, .. }, parlando_night_freight::Briefing::Routing { announcement: ra, .. }) => {
            (fa.clone(), ra.clone())
        }
        _ => panic!("wrong briefings"),
    };
    let id = match (&fa, &ra) {
        (Some(Announcement::LateOrder { .. }), None) => "late-bananas",
        (None, Some(Announcement::EngineFailure { .. })) => "e2-fails",
        other => panic!("one role must be told: {other:?}"),
    }
    .to_string();
    assert!(candidate.is_empty() || candidate == id);
    // Nobody plans anything: the second run fails and uses the budget.
    d.ready(FREIGHT, true).unwrap();
    d.ready(ROUTING, true).unwrap();
    let run = d.view(FREIGHT).last_run.unwrap();
    assert_eq!((run.act, run.number, run.success), (2, 2, false));
    d.finish_replay();
    assert_eq!(d.view(FREIGHT).phase, Phase::ScenarioDone);
    d.proceed();
    (serde_json::to_value(d.game.completion().unwrap()).unwrap(), id)
}

/// Both disruption candidates can occur, and checkpoint recovery after every
/// action leads to the same result as an uninterrupted session.
#[test]
fn disruption_leads_to_act_two_and_survives_checkpoints() {
    let mut ids = std::collections::BTreeSet::new();
    for seed in 0..12 {
        let (control, id) = play_disruption(seed, false);
        let (restored, _) = play_disruption(seed, true);
        assert_eq!(control, restored, "seed {seed}");
        let score = &control["scores"][0];
        assert_eq!(score["replanned"], Value::Bool(false));
        assert_eq!(score["runs_used"], 2);
        ids.insert(id);
    }
    assert_eq!(ids.len(), 2, "both disruption candidates are selectable by seed");
}

/// Using the last permitted run for a success leaves no budget for a replan,
/// so the day is shown to the end.
#[test]
fn no_disruption_when_the_budget_is_spent() {
    let sc = builtin("corning-juice-disrupted").unwrap();
    let mut d = Driver::new(&["corning-juice-disrupted"], 3, Some(1), false);
    d.run_plan(&sc.reference_plan);
    let run = d.view(FREIGHT).last_run.unwrap();
    assert!(run.success && run.interrupted_at.is_none());
    d.finish_replay();
    assert_eq!(d.view(FREIGHT).phase, Phase::ScenarioDone);
    assert!(!d.view(FREIGHT).scores[0].replanned);
}

/// The shipped scenarios have no disruptions: a success ends the scenario.
#[test]
fn shipped_corning_juice_ends_on_success() {
    let sc = builtin("corning-juice").unwrap();
    let mut d = Driver::new(&["corning-juice"], 3, None, false);
    d.run_plan(&sc.reference_plan);
    let run = d.view(FREIGHT).last_run.unwrap();
    assert!(run.success && run.interrupted_at.is_none());
    d.finish_replay();
    assert_eq!(d.view(FREIGHT).phase, Phase::ScenarioDone);
}

/// Several scenarios in sequence; Continue advances and resets per-scenario state.
#[test]
fn scenario_sequence() {
    let mut d = Driver::new(&["tutorial", "corning-juice"], 5, None, false);
    d.run_plan(&builtin("tutorial").unwrap().reference_plan);
    d.finish_replay();
    d.proceed();
    let v = d.view(FREIGHT);
    assert_eq!((v.scenario_index, v.scenario_count, v.scenario_id.as_str()), (1, 2, "corning-juice"));
    assert_eq!((v.phase, v.runs_used, v.act), (Phase::Planning, 0, 1));
    assert!(v.last_run.is_none());
    assert!(jobs_of(&v).is_empty(), "notes start empty in every scenario");
    assert_eq!(v.scores.len(), 1);
    assert!(d.game.completion().is_none());
}

/// Analysis metadata: the actor of an edit, full notes and outcomes of a run.
#[test]
fn analysis_metadata() {
    let sc = builtin("tutorial").unwrap();
    let mut d = tutorial();
    d.edit(FREIGHT, add_job("E1", "corning", 0, couple(CarKind::Boxcar, 1)));
    assert!(matches!(d.game.metadata(), Some(Analysis::Edit { actor: Seat::Freight })));
    d.edit(ROUTING, add_trip("E1", 1, "dansville"));
    assert!(matches!(d.game.metadata(), Some(Analysis::Edit { actor: Seat::Routing })));
    // A rejected edit does not replace the metadata.
    assert!(d.act(ROUTING, Action::Edit { edit: add_trip("E1", 0, "avon") }).is_err());
    assert!(matches!(d.game.metadata(), Some(Analysis::Edit { actor: Seat::Routing })));
    d.ready(FREIGHT, true).unwrap();
    assert!(d.game.metadata().is_none(), "non-edit, non-run actions clear the metadata");
    d.write_notes(FREIGHT, &sc.reference_plan);
    d.write_notes(ROUTING, &late_routing_notes(&sc));
    d.ready(FREIGHT, true).unwrap();
    d.ready(ROUTING, true).unwrap();
    match d.game.metadata() {
        Some(Analysis::Run { notes, merged, unreached, actual, number, .. }) => {
            assert_eq!(*number, 1);
            assert_eq!(notes, &late_routing_notes(&sc));
            assert!(merged.engines["E1"].iter().any(|s| !s.ops.is_empty()));
            assert_eq!(unreached.len(), 1, "the delivery found no engine");
            assert!(!actual.success);
        }
        other => panic!("{other:?}"),
    }
    d.act(FREIGHT, Action::ReplayFinished).unwrap();
    assert!(d.game.metadata().is_none());
}

/// Keys that Freight alone may see and keys that Routing alone may see.
const FREIGHT_ONLY: [&str; 7] = ["orders", "cars", "stock", "factories", "load_hours", "deliver_hours", "deadline"];
const ROUTING_ONLY: [&str; 3] = ["travel_times", "restrictions", "capacities"];

/// Collects every object key outside the shared `last_run` replay.
fn private_keys(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, v) in map {
                if k == "last_run" {
                    continue;
                }
                out.push(k.clone());
                private_keys(v, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| private_keys(i, out)),
        _ => {}
    }
}

/// Checks one pair of views against the information boundary.
fn assert_boundary(d: &Driver, marker_f: &str, marker_r: &str, check_markers: bool) {
    let (f, r) = (d.json(FREIGHT), d.json(ROUTING));
    assert_eq!(f["briefing"]["type"], "freight");
    assert_eq!(r["briefing"]["type"], "routing");
    assert_eq!(f["notes"]["type"], "freight");
    assert_eq!(r["notes"]["type"], "routing");
    let (mut fk, mut rk) = (vec![], vec![]);
    private_keys(&f, &mut fk);
    private_keys(&r, &mut rk);
    for key in ROUTING_ONLY {
        assert!(!fk.iter().any(|k| k == key), "Freight view leaks {key}");
    }
    for key in FREIGHT_ONLY {
        assert!(!rk.iter().any(|k| k == key), "Routing view leaks {key}");
    }
    // Trips, stays and their hours are Routing's; jobs and cars are Freight's.
    for key in ["trips", "stays", "engines"] {
        assert!(f["notes"].get(key).is_none(), "Freight notes expose {key}");
    }
    assert!(r["notes"].get("jobs").is_none(), "Routing notes expose jobs");
    for e in f["map"]["engines"].as_array().unwrap() {
        assert!(e["available_from"].is_null(), "engine availability is Routing's fact");
    }
    for e in r["map"]["engines"].as_array().unwrap() {
        assert!(e["available_from"].is_number());
    }
    if check_markers {
        let (ft, rt) = (f.to_string(), r.to_string());
        assert!(ft.contains(marker_f) && !ft.contains(marker_r), "Freight view: {ft}");
        assert!(rt.contains(marker_r) && !rt.contains(marker_f), "Routing view: {rt}");
    }
}

/// No view contains the partner's notes or briefing in any phase.
#[test]
fn information_boundary_in_every_phase() {
    let sc = builtin("corning-juice-disrupted").unwrap();
    let mut d = Driver::new(&["corning-juice-disrupted"], 4, None, false);
    // Distinct markers that occur only in the owner's notes: a job of seven
    // cars (Freight) and a departure at 19:00 (Routing, engine E3).
    let mark = |d: &mut Driver| {
        d.edit(FREIGHT, add_job("E1", "avon", 20, couple(CarKind::Boxcar, 7)));
        d.edit(ROUTING, add_trip("E3", 19, "corning"));
    };
    let (mf, mr) = ("\"count\":7", "\"depart\":19");
    mark(&mut d);
    // Planning, before any run.
    assert_boundary(&d, mf, mr, true);
    d.ready(FREIGHT, true).unwrap();
    assert_boundary(&d, mf, mr, true);
    // Replaying: a failed run (the naive plan), with the markers added to the notes.
    d.write_notes(FREIGHT, &sc.naive_plan);
    d.write_notes(ROUTING, &sc.naive_plan);
    mark(&mut d);
    d.ready(FREIGHT, true).unwrap();
    d.ready(ROUTING, true).unwrap();
    assert_eq!(d.view(FREIGHT).phase, Phase::Replaying);
    // The film shows what happened, including a job that found no engine, so from
    // the first run on the markers may legitimately appear in both views.
    assert_boundary(&d, mf, mr, false);
    // Planning after a failed run.
    d.finish_replay();
    assert_boundary(&d, mf, mr, false);
    // Replaying an interrupted success, then planning in act 2.
    d.write_notes(FREIGHT, &sc.reference_plan);
    d.write_notes(ROUTING, &sc.reference_plan);
    mark(&mut d);
    d.ready(FREIGHT, true).unwrap();
    d.ready(ROUTING, true).unwrap();
    assert!(d.view(FREIGHT).last_run.unwrap().interrupted_at.is_some());
    assert_boundary(&d, mf, mr, false);
    d.finish_replay();
    assert_eq!(d.view(FREIGHT).act, 2);
    assert_boundary(&d, mf, mr, false);
    // One-sided announcements.
    let (f, r) = (d.json(FREIGHT), d.json(ROUTING));
    let told = |v: &Value| !v["briefing"]["announcement"].is_null();
    assert_ne!(told(&f), told(&r), "exactly one role is told the details");
    assert!(d.view(FREIGHT).map.start_hour > 0);
    // Scenario done and finished (the replan fails and spends no more than the budget).
    let mut spent = 2;
    while d.view(FREIGHT).phase == Phase::Planning && spent < 7 {
        d.ready(FREIGHT, true).unwrap();
        d.ready(ROUTING, true).unwrap();
        assert_boundary(&d, mf, mr, false);
        d.finish_replay();
        spent += 1;
    }
    assert_eq!(d.view(FREIGHT).phase, Phase::ScenarioDone);
    assert_boundary(&d, mf, mr, false);
    d.proceed();
    assert_eq!(d.view(FREIGHT).phase, Phase::Finished);
    assert_boundary(&d, mf, mr, false);
}

/// The Freight role can be seated at B.
#[test]
fn freight_seat_b() {
    let config = Config { scenarios: Some(vec!["tutorial".into()]), freight_seat: Some("B".into()), max_runs: None };
    let g = NightFreight::init(config, 0).unwrap();
    assert_eq!(g.view_a().role, Seat::Routing);
    assert_eq!(g.view_b().role, Seat::Freight);
    let bad = |c: Config| NightFreight::init(c, 0).is_err();
    assert!(bad(Config { scenarios: Some(vec!["nope".into()]), freight_seat: None, max_runs: None }));
    assert!(bad(Config { scenarios: Some(vec![]), freight_seat: None, max_runs: None }));
    assert!(bad(Config { scenarios: None, freight_seat: Some("c".into()), max_runs: None }));
    assert!(bad(Config { scenarios: None, freight_seat: None, max_runs: Some(0) }));
    // The default configuration plays the three built-in scenarios.
    let g = NightFreight::init(Config { scenarios: None, freight_seat: None, max_runs: None }, 0).unwrap();
    assert_eq!(g.view_a().scenario_count, 3);
}
