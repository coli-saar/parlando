//! Generates `scenarios.yaml` for `parlando test` from the native game.
//!
//! The component scenarios record both role views and the completion after
//! every action of two scripted sessions, so that the compiled component can be
//! compared against the native implementation, including rejected actions and
//! checkpoint recovery (`recover: true`). Every accepted step also pins down the
//! notices: the actor is always notified, and the partner only when its own
//! view changed, so a note edit (private) sends the partner nothing. Because the expected views are large,
//! they are generated rather than written by hand:
//!
//! ```sh
//! GENERATE_SCENARIOS=1 cargo test --test component_scenarios
//! ```
//!
//! Without the variable the test checks that the committed file is current.

use parlando_game_sdk::{Game, Role};
use parlando_night_freight::notes::{JointNotes, NoteEdit};
use parlando_night_freight::plan::{LoadFilter, Op};
use parlando_night_freight::world::CarKind;
use parlando_night_freight::scenario::builtin;
use parlando_night_freight::{Action, Analysis, Config, NightFreight, RoleNotes};
use serde_json::{json, Value};

/// Records the frames of a scripted session.
struct Recorder {
    game: NightFreight,
    steps: Vec<Value>,
}

/// Both role views and the completion, in the form `parlando test` compares.
fn frame(game: &NightFreight) -> Value {
    let mut frame = json!({
        "a": serde_json::to_value(game.view_a()).unwrap(),
        "b": serde_json::to_value(game.view_b()).unwrap(),
    });
    if let Some(done) = game.completion() {
        frame["completion"] = serde_json::to_value(done).unwrap();
    }
    frame
}

/// The other role.
fn partner(role: Role) -> Role {
    if role == Role::A {
        Role::B
    } else {
        Role::A
    }
}

/// One role's view as JSON.
fn frame_of(game: &NightFreight, role: Role) -> Value {
    let view = if role == Role::A {
        game.view_a()
    } else {
        game.view_b()
    };
    serde_json::to_value(view).unwrap()
}

/// The role's letter as written in scenario files.
fn role_name(role: Role) -> &'static str {
    if role == Role::A {
        "A"
    } else {
        "B"
    }
}

impl Recorder {
    fn new(config: Value, seed: u64) -> (Self, Value) {
        let scenarios = config["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect();
        let game = NightFreight::init(
            Config {
                scenarios: Some(scenarios),
                freight_seat: None,
                max_runs: config["max_runs"].as_u64().map(|n| n as u8),
            },
            seed,
        )
        .unwrap();
        let initial = frame(&game);
        (
            Self {
                game,
                steps: vec![],
            },
            initial,
        )
    }

    /// Applies an action, checking the expected rejection, and records the frame.
    fn step(&mut self, actor: Role, action: Action, reject: Option<&str>, recover: bool) {
        let json_action = serde_json::to_value(&action).unwrap();
        let partner_before = frame_of(&self.game, partner(actor));
        let outcome = self.game.step(actor, action);
        match (&outcome, reject) {
            (Ok(observed), None) => {
                assert!(observed.a.is_none() && observed.b.is_none());
            }
            (Err(r), Some(code)) => assert_eq!(r.code(), code),
            (got, want) => panic!(
                "step outcome {:?}, expected rejection {want:?}",
                got.as_ref().err().map(|r| r.code())
            ),
        }
        let mut step = json!({
            "actor": role_name(actor),
            "action": json_action,
            "expect": frame(&self.game),
        });
        if let Some(code) = reject {
            step["reject"] = json!(code);
        } else {
            // The actor is always notified; the partner only if its view changed.
            let partner_notice = if frame_of(&self.game, partner(actor)) == partner_before {
                Value::Null
            } else {
                json!({})
            };
            step["notices"] = if actor == Role::A {
                json!({"a": {}, "b": partner_notice})
            } else {
                json!({"a": partner_notice, "b": {}})
            };
        }
        if recover {
            step["recover"] = json!(true);
        }
        self.steps.push(step);
    }

    fn ok(&mut self, actor: Role, action: Action) {
        self.step(actor, action, None, false);
    }

    fn edit(&mut self, actor: Role, edit: NoteEdit) {
        self.ok(actor, Action::Edit { edit });
    }

    /// Rewrites a role's own half of the notes so that it equals `target`.
    fn write(&mut self, actor: Role, target: &JointNotes) {
        let current = if actor == Role::A { self.game.view_a().notes } else { self.game.view_b().notes };
        match current {
            RoleNotes::Freight { jobs, .. } => {
                if jobs != target.freight.jobs {
                    for _ in 0..jobs.len() {
                        self.edit(actor, NoteEdit::RemoveJob { index: 0 });
                    }
                    for j in &target.freight.jobs {
                        self.edit(
                            actor,
                            NoteEdit::AddJob { engine: j.engine.clone(), station: j.station.clone(), hour: j.hour, op: j.op.clone() },
                        );
                    }
                }
            }
            RoleNotes::Routing { engines, .. } => {
                for (engine, trips) in &target.routing.engines {
                    let have = engines.get(engine).cloned().unwrap_or_default();
                    if have != *trips {
                        if !have.is_empty() {
                            self.edit(actor, NoteEdit::TruncateTrips { engine: engine.clone(), from: 0 });
                        }
                        for t in trips {
                            self.edit(actor, NoteEdit::AddTrip { engine: engine.clone(), depart: t.depart, to: t.to.clone() });
                        }
                    }
                }
            }
        }
    }

    /// Both roles write their half of the notes and declare ready.
    fn run(&mut self, notes: &JointNotes) {
        self.write(Role::A, notes);
        self.write(Role::B, notes);
        self.ok(Role::A, Action::SetReady { ready: true });
        self.ok(Role::B, Action::SetReady { ready: true });
    }

    fn both(&mut self, action: Action, recover_second: bool) {
        self.ok(Role::A, action.clone());
        self.step(Role::B, action, None, recover_second);
    }
}

/// A session that exercises rejections, a failed run, a replan of the notes,
/// success, and completion, with recovery in four different phases.
fn tutorial_session() -> Value {
    let sc = builtin("tutorial").unwrap();
    let (mut r, initial) = Recorder::new(json!({"scenarios": ["tutorial"]}), 1);
    r.step(Role::B, Action::ReplayFinished, Some("wrong_phase"), false);
    r.step(Role::A, Action::Continue, Some("wrong_phase"), false);
    let trip = |depart: u8, to: &str| Action::Edit { edit: NoteEdit::AddTrip { engine: "E1".into(), depart, to: to.into() } };
    let job = |station: &str, op: Op| Action::Edit {
        edit: NoteEdit::AddJob { engine: "E1".into(), station: station.into(), hour: 0, op },
    };
    r.step(Role::B, trip(0, "avon"), Some("not_adjacent"), false);
    r.step(Role::B, trip(0, "nowhere"), Some("unknown_station"), true);
    r.step(Role::B, Action::Edit { edit: NoteEdit::RemoveJob { index: 0 } }, Some("not_your_notes"), false);
    r.step(
        Role::A,
        job("corning", Op::Deliver { order: "O7".into() }),
        Some("unknown_order"),
        false,
    );
    r.step(
        Role::A,
        job("corning", Op::Couple { kind: CarKind::Boxcar, load: LoadFilter::Any, count: 0 }),
        Some("invalid_count"),
        false,
    );
    // First attempt: the oranges are never loaded, so the run fails.
    let naive = sc.naive_plan.clone();
    r.write(Role::A, &naive);
    r.write(Role::B, &naive);
    r.step(Role::A, Action::SetReady { ready: true }, None, true);
    r.step(Role::A, Action::SetReady { ready: true }, Some("no_change"), false);
    r.ok(Role::B, Action::SetReady { ready: true });
    r.step(Role::A, Action::SetReady { ready: false }, Some("wrong_phase"), true);
    r.both(Action::ReplayFinished, false);
    // Second attempt: Freight adds the loading.
    let reference = sc.reference_plan.clone();
    r.write(Role::A, &reference);
    r.write(Role::B, &reference);
    r.ok(Role::B, Action::SetReady { ready: true });
    r.ok(Role::A, Action::SetReady { ready: true });
    r.both(Action::ReplayFinished, true);
    r.step(Role::A, Action::Continue, None, false);
    r.step(Role::A, Action::Continue, Some("no_change"), false);
    r.step(Role::B, Action::Continue, None, true);
    json!({
        "name": "Tutorial: rejections, a failed run, a successful run and completion",
        "seed": 1,
        "config": {"scenarios": ["tutorial"]},
        "initial": initial,
        "steps": r.steps,
    })
}

/// The first seed whose disruption is the engine failure.
fn engine_failure_seed() -> u64 {
    let sc = builtin("corning-juice-disrupted").unwrap();
    (0..64)
        .find(|&seed| {
            let (mut r, _) = Recorder::new(json!({"scenarios": ["corning-juice-disrupted"]}), seed);
            r.run(&sc.reference_plan);
            matches!(r.game.metadata(), Some(Analysis::Run { disruption: Some(id), .. }) if id == "e2-fails")
        })
        .expect("a seed selects the engine failure")
}

/// A session with a disruption: the reference plan succeeds, is cut short by
/// the failure of E2, and the pair replans with empty notes, which fails and
/// spends the run budget.
fn disruption_session() -> Value {
    let sc = builtin("corning-juice-disrupted").unwrap();
    let seed = engine_failure_seed();
    let config = json!({"scenarios": ["corning-juice-disrupted"], "max_runs": 2});
    let (mut r, initial) = Recorder::new(config.clone(), seed);
    r.run(&sc.reference_plan);
    r.both(Action::ReplayFinished, true);
    r.ok(Role::A, Action::SetReady { ready: true });
    r.ok(Role::B, Action::SetReady { ready: true });
    r.both(Action::ReplayFinished, true);
    r.both(Action::Continue, false);
    json!({
        "name": "Corning juice with a disruption: interrupted by an engine failure, replanned and abandoned",
        "seed": seed,
        "config": config,
        "initial": initial,
        "steps": r.steps,
    })
}

/// The complete YAML text of `scenarios.yaml`.
fn build() -> String {
    serde_yaml::to_string(&json!([tutorial_session(), disruption_session()])).unwrap()
}

/// Regenerates the file with `GENERATE_SCENARIOS=1`, otherwise checks it.
#[test]
fn component_scenarios_file_is_current() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../scenarios.yaml");
    let text = build();
    if std::env::var_os("GENERATE_SCENARIOS").is_some() {
        std::fs::write(path, &text).unwrap();
    } else {
        let have = std::fs::read_to_string(path).expect("scenarios.yaml exists");
        assert!(have == text, "scenarios.yaml is stale: run GENERATE_SCENARIOS=1 cargo test --test component_scenarios");
    }
}
