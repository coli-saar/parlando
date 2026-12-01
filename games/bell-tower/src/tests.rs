//! Rule tests: the intended solution of each chamber, the sketch's wrong tries,
//! private information, what each role perceives of each kind of action, and
//! rejection without side effects.
//!
//! `write_scenarios` (ignored by default) regenerates `scenarios.yaml` from
//! the scripted solutions so that `parlando test` checks the compiled
//! component against the same frames.

use super::*;
use parlando_game_sdk::Role::{A, B};

/// Starts a session in `chamber` with a fixed seed.
fn at(chamber: u8) -> BellTower {
    BellTower::init(Config { start_chamber: Some(chamber) }, 7).unwrap()
}

/// What the host sends one role about an accepted action: `None` for nothing, otherwise the
/// notice, which carries the role's observation if the game gave it one.
pub(crate) type Notice = Option<Option<Observation>>;

/// Applies an action that must be accepted and returns what each role is sent, as `[A, B]`.
///
/// This is the host's notification rule: the actor is always notified; the other role
/// is notified iff it has an observation or its view changed.
pub(crate) fn ok(g: &mut BellTower, r: Role, a: Action) -> [Notice; 2] {
    let other = if r == A { B } else { A };
    let before = g.state.view(other);
    let seen = match g.step(r, a) {
        Ok(seen) => seen,
        Err(e) => panic!("{r:?} {a:?} rejected: {}; options {:?}", e.code(), labels(g, r)),
    };
    let changed = g.state.view(other) != before;
    let notice = |role: Role, obs: Option<Observation>| {
        (role == r || obs.is_some() || (role == other && changed)).then_some(obs)
    };
    [notice(A, seen.a), notice(B, seen.b)]
}

/// The notice `role` received from `notices`, which must exist.
fn sent(notices: &[Notice; 2], role: Role) -> Option<Observation> {
    notices[usize::from(role == B)].clone().unwrap_or_else(|| panic!("{role:?} was sent nothing"))
}

/// Labels of the actions open to `r`.
fn labels(g: &BellTower, r: Role) -> Vec<String> {
    g.state.view(r).actions.into_iter().map(|c| c.label).collect()
}

/// The hoist in chamber 1: B and the sandbag lift A, then the crate lifts B.
fn hoist_script() -> Vec<(Role, Action)> {
    vec![
        (B, Action::PickUp),
        (B, Action::ThrowOver),
        (B, Action::Grab { end: 1 }),
        (B, Action::TieLoad { end: 1, load: Load::Sandbag }),
        (A, Action::Hang { end: 0 }),
        (B, Action::Hang { end: 1 }),
        (A, Action::Stand),
        (A, Action::TieLoad { end: 0, load: Load::Crate }),
        (A, Action::LetGo),
        (B, Action::Untie { end: 1 }),
        (B, Action::LetGo),
        (A, Action::GoOn),
    ]
}

/// The traverse in chamber 2: hoist A, take the rope up, span the gap, and B crosses.
fn traverse_script(post: u8) -> Vec<(Role, Action)> {
    vec![
        (B, Action::PickUp),
        (B, Action::Walk { to: Place::BeamFoot }),
        (B, Action::ThrowOver),
        (B, Action::Grab { end: 1 }),
        (B, Action::TieLoad { end: 1, load: Load::Sandbag }),
        (A, Action::Walk { to: Place::BeamFoot }),
        (A, Action::Hang { end: 0 }),
        (B, Action::Hang { end: 1 }),
        (A, Action::Stand),
        (B, Action::Untie { end: 1 }),
        (B, Action::LetGo),
        (A, Action::TakeDown),
        (B, Action::Walk { to: Place::Hall }),
        (B, Action::Walk { to: Place::NearGallery }),
        (A, Action::TieRing { end: 0 }),
        (A, Action::ThrowTo { end: 1 }),
        (B, Action::TiePost { end: 1, post }),
        (B, Action::Cross),
        (B, Action::GoOn),
    ]
}

/// The bell in chamber 3: hoist A, tie the wheel, A slides down, both hang on one end.
fn bell_script() -> Vec<(Role, Action)> {
    vec![
        (A, Action::PickUp),
        (A, Action::ThrowOver),
        (B, Action::Grab { end: 1 }),
        (B, Action::TieLoad { end: 1, load: Load::Sandbag }),
        (A, Action::Hang { end: 0 }),
        (B, Action::Hang { end: 1 }),
        (A, Action::Stand),
        (A, Action::TieWheel { end: 0 }),
        (A, Action::SlideDown),
        (A, Action::Hang { end: 1 }),
    ]
}

/// The seeded post carrying the hidden ring.
fn ring_post(g: &BellTower) -> u8 {
    g.state.ring_post()
}

#[test]
fn empty_config_starts_in_the_hoist() {
    use parlando_game_sdk::{ComponentValue, GameValue};
    let value = ComponentValue::from_typed(&serde_json::json!({})).unwrap();
    let bytes = value.to_schema_messagepack(&Config::schema()).unwrap();
    let config = parlando_game_sdk::decode_declared(&bytes).unwrap();
    let g = BellTower::init(config, 1).unwrap();
    assert_eq!(g.view_a().chamber, 1);
    assert_eq!(g.view_b().place, Place::Floor);
    assert!(BellTower::init(Config { start_chamber: Some(4) }, 1).is_err());
}

#[test]
fn full_climb_rings_the_bell() {
    let mut g = at(1);
    for (r, a) in hoist_script() {
        ok(&mut g, r, a);
    }
    assert_eq!(g.view_a().chamber, 2);
    let post = ring_post(&g);
    for (r, a) in traverse_script(post) {
        ok(&mut g, r, a);
    }
    assert_eq!(g.view_b().chamber, 3);
    for (r, a) in bell_script() {
        ok(&mut g, r, a);
    }
    let done = g.completion().expect("the bell rang");
    assert!(done.rung);
    assert_eq!(done.restarts, 0);
    assert!(g.view_a().actions.is_empty());
    assert_eq!(g.step(A, Action::Restart).unwrap_err().code(), "finished");
}

#[test]
fn hauling_alone_lifts_a_partner_an_inch() {
    let mut g = at(1);
    ok(&mut g, B, Action::PickUp);
    ok(&mut g, B, Action::ThrowOver);
    ok(&mut g, B, Action::Grab { end: 1 });
    ok(&mut g, A, Action::Hang { end: 0 });
    let n = ok(&mut g, B, Action::Haul);
    assert_eq!(sent(&n, B).map(|o| (o.cue, o.who)), Some((Cue::Inched, Some(Who::You))));
    assert_eq!(sent(&n, A).map(|o| (o.cue, o.who)), Some((Cue::Inched, Some(Who::Partner))));
    assert_eq!(g.view_a().place, Place::Floor);
}

#[test]
fn hanging_on_one_end_alone_runs_the_rope_off() {
    let mut g = at(1);
    ok(&mut g, A, Action::PickUp);
    ok(&mut g, A, Action::ThrowOver);
    let n = ok(&mut g, A, Action::Hang { end: 0 });
    assert_eq!(sent(&n, B).map(|o| (o.cue, o.who)), Some((Cue::RanOff, None)));
    assert_eq!(sent(&n, A).map(|o| o.cue), Some(Cue::RanOff));
    assert!(!g.view_a().rope.over_beam);
    assert!(g.view_a().hanging.is_none());
}

#[test]
fn crate_cannot_lift_b_while_the_sandbag_is_on() {
    let mut g = at(1);
    let mut n = [None, None];
    for (r, a) in hoist_script().into_iter().take(9) {
        n = ok(&mut g, r, a);
    }
    assert_eq!(g.view_b().place, Place::Floor);
    assert_eq!(sent(&n, B).map(|o| o.cue), Some(Cue::Taut), "A's letting go leaves the rope taut");
    ok(&mut g, B, Action::Untie { end: 1 });
    assert_eq!(g.view_b().place, Place::Loft);
    assert!(g.view_a().loads.iter().any(|l| l.load == Load::Crate && l.place == Place::Floor));
}

#[test]
fn the_crate_is_visible_only_from_the_loft() {
    let mut g = at(1);
    assert!(g.view_a().loads.iter().all(|l| l.load != Load::Crate));
    for (r, a) in hoist_script().into_iter().take(6) {
        ok(&mut g, r, a);
    }
    assert_eq!(g.view_a().place, Place::Loft);
    assert!(g.view_a().loads.iter().any(|l| l.load == Load::Crate));
    assert!(g.view_b().loads.iter().all(|l| l.load != Load::Crate));
    assert!(g.view_b().partner.is_some(), "B glimpses A through the hatch");
    assert_eq!(g.view_b().visible, [Place::Floor]);
    assert_eq!(g.view_b().glimpsed, [Place::Loft]);
    assert_eq!(g.view_a().visible, [Place::Floor, Place::Loft]);
}

#[test]
fn carrying_an_end_up_the_stairs_runs_out_of_rope() {
    let mut g = at(2);
    for (r, a) in traverse_script(0).into_iter().take(9) {
        ok(&mut g, r, a);
    }
    ok(&mut g, B, Action::Untie { end: 1 });
    ok(&mut g, B, Action::Stand);
    ok(&mut g, B, Action::Walk { to: Place::Hall });
    assert_eq!(g.view_b().place, Place::Hall);
    let n = ok(&mut g, B, Action::Walk { to: Place::NearGallery });
    let seen = sent(&n, B).unwrap();
    assert_eq!((seen.cue, seen.who, seen.to), (Cue::RopeShort, Some(Who::You), Some(Place::NearGallery)));
    assert_eq!(g.view_b().place, Place::Hall);
}

#[test]
fn only_the_far_gallery_sees_the_ring_post_and_wrong_posts_slip() {
    let mut g = at(2);
    let post = ring_post(&g);
    for (r, a) in traverse_script(post).into_iter().take(16) {
        ok(&mut g, r, a);
    }
    let b = g.view_b();
    assert_eq!(b.place, Place::NearGallery);
    assert!(b.posts.iter().all(|p| !p.ring));
    assert_eq!(b.posts.iter().map(|p| p.index).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    let a = g.view_a();
    assert_eq!(a.posts.iter().map(|p| p.index).collect::<Vec<_>>(), [4, 3, 2, 1, 0]);
    assert_eq!(a.posts.iter().filter(|p| p.ring).map(|p| p.index).collect::<Vec<_>>(), [post]);
    let wrong = (post + 1) % 5;
    let n = ok(&mut g, B, Action::TiePost { end: 1, post: wrong });
    let seen = sent(&n, A).unwrap();
    assert_eq!((seen.cue, seen.who, seen.post), (Cue::KnotSlipped, Some(Who::Partner), Some(wrong)));
    assert!(g.view_b().holding.contains(&1));
    assert_eq!(g.step(B, Action::Cross).unwrap_err().code(), "unavailable");
    ok(&mut g, B, Action::TiePost { end: 1, post });
    ok(&mut g, B, Action::Cross);
    assert_eq!(g.view_b().place, Place::FarGallery);
}

#[test]
fn one_player_and_the_sandbag_only_creak_the_wheel() {
    let mut g = at(3);
    let mut n = [None, None];
    for (r, a) in bell_script().into_iter().take(8) {
        n = ok(&mut g, r, a);
    }
    let seen = sent(&n, B).unwrap();
    assert_eq!((seen.cue, seen.amount), (Cue::Creaked, 75));
    assert!(g.completion().is_none());
    assert!(g.view_a().plaque);
    assert!(!g.view_b().plaque);
}

#[test]
fn rejection_changes_nothing() {
    let mut g = at(1);
    let before = (g.view_a(), g.view_b());
    assert_eq!(g.step(A, Action::ThrowOver).unwrap_err().code(), "unavailable");
    assert_eq!(g.step(B, Action::Walk { to: Place::Frame }).unwrap_err().code(), "unavailable");
    assert_eq!((g.view_a(), g.view_b()), before);
}

#[test]
fn restart_restores_the_chamber() {
    let mut g = at(1);
    let fresh = g.view_a().rope.clone();
    ok(&mut g, A, Action::PickUp);
    ok(&mut g, A, Action::ThrowOver);
    ok(&mut g, B, Action::Restart);
    assert_eq!(g.view_a().rope, fresh);
    ok(&mut g, A, Action::PickUp);
}

#[test]
fn the_broken_ladder_and_the_gap_answer_back() {
    let mut g = at(1);
    let n = ok(&mut g, A, Action::Climb);
    assert_eq!(sent(&n, B).map(|o| o.cue), Some(Cue::LadderSnapped));
    assert_eq!(g.view_a().place, Place::Floor);
}

/// The cue, who caused it relative to the observer, and where it happened, for one role's notice.
fn cue_of(notices: &[Notice; 2], role: Role) -> (Cue, Option<Who>, Option<Place>) {
    let o = sent(notices, role).unwrap_or_else(|| panic!("{role:?} was notified without an observation"));
    (o.cue, o.who, o.place)
}

#[test]
fn lasting_changes_notify_the_partner_through_the_view_alone() {
    let mut g = at(2);
    let n = ok(&mut g, B, Action::PickUp);
    assert_eq!(n, [Some(None), Some(None)], "A sees B take the coil: a view change, no observation");
    let n = ok(&mut g, B, Action::Walk { to: Place::BeamFoot });
    assert_eq!(n, [Some(None), Some(None)], "a walk the rope allows leaves no trace-less outcome");
    assert_eq!(g.view_a().partner.map(|p| p.place), Some(Place::BeamFoot));
}

#[test]
fn every_accepted_action_is_perceivable_by_the_partner() {
    // The tower's sight lines cover every place, so no action is private: the partner
    // always either observes it or sees its view change.
    for seed in 0..120u64 {
        let mut g = BellTower::init(Config { start_chamber: Some(1 + (seed % 3) as u8) }, seed).unwrap();
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for _ in 0..150 {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            let r = if rng % 2 == 0 { A } else { B };
            let options = g.state.view(r).actions;
            if options.is_empty() {
                break;
            }
            let action = options[(rng >> 8) as usize % options.len()].action;
            let n = ok(&mut g, r, action);
            assert!(n[0].is_some() && n[1].is_some(), "seed {seed}: {r:?} {action:?} reached only {n:?}");
        }
    }
}

#[test]
fn a_haul_against_a_pinned_end_is_held_fast_for_both() {
    let mut g = at(1);
    ok(&mut g, B, Action::PickUp);
    ok(&mut g, B, Action::ThrowOver);
    ok(&mut g, A, Action::Grab { end: 0 });
    ok(&mut g, B, Action::Grab { end: 1 });
    let n = ok(&mut g, B, Action::Haul);
    assert_eq!(cue_of(&n, B), (Cue::HeldFast, Some(Who::You), Some(Place::Floor)));
    assert_eq!(cue_of(&n, A), (Cue::HeldFast, Some(Who::Partner), Some(Place::Floor)));
}

#[test]
fn failed_walks_name_the_walker_and_the_destination_for_both() {
    let mut g = at(2);
    ok(&mut g, B, Action::PickUp);
    ok(&mut g, A, Action::Grab { end: 0 });
    let n = ok(&mut g, B, Action::Walk { to: Place::BeamFoot });
    assert_eq!(cue_of(&n, B), (Cue::Tugged, Some(Who::You), Some(Place::Hall)));
    let seen = sent(&n, A).unwrap();
    assert_eq!((seen.who, seen.to, seen.end), (Some(Who::Partner), Some(Place::BeamFoot), Some(0)));
    ok(&mut g, A, Action::LetGo);
    ok(&mut g, B, Action::Walk { to: Place::BeamFoot });
    ok(&mut g, B, Action::TieLoad { end: 1, load: Load::Sandbag });
    let n = ok(&mut g, B, Action::Walk { to: Place::Hall });
    assert_eq!(cue_of(&n, B), (Cue::TooHeavy, Some(Who::You), Some(Place::BeamFoot)));
    assert_eq!(cue_of(&n, A), (Cue::TooHeavy, Some(Who::Partner), Some(Place::BeamFoot)));
}

#[test]
fn a_caught_knot_and_a_balked_jump_are_seen_across_the_chamber() {
    let mut g = at(2);
    let post = ring_post(&g);
    let mut n = [None, None];
    for (r, a) in traverse_script(post).into_iter().take(17) {
        n = ok(&mut g, r, a);
    }
    assert_eq!(cue_of(&n, B), (Cue::KnotCaught, Some(Who::You), Some(Place::NearGallery)));
    assert_eq!(cue_of(&n, A), (Cue::KnotCaught, Some(Who::Partner), Some(Place::NearGallery)));
    let mut g = at(2);
    ok(&mut g, B, Action::Walk { to: Place::NearGallery });
    let n = ok(&mut g, B, Action::Jump);
    assert_eq!(cue_of(&n, B), (Cue::Balked, Some(Who::You), Some(Place::NearGallery)));
    assert_eq!(cue_of(&n, A), (Cue::Balked, Some(Who::Partner), Some(Place::NearGallery)), "A glimpses the gallery from the hall");
}

#[test]
fn moving_on_restarting_and_the_bell_are_heard_throughout_the_chamber() {
    let mut g = at(1);
    let mut n = [None, None];
    for (r, a) in hoist_script() {
        n = ok(&mut g, r, a);
    }
    assert_eq!(cue_of(&n, A), (Cue::ClimbedOn, None, None));
    assert_eq!(cue_of(&n, B), (Cue::ClimbedOn, None, None));
    let n = ok(&mut g, B, Action::Restart);
    assert_eq!(cue_of(&n, B), (Cue::Restarted, Some(Who::You), None));
    assert_eq!(cue_of(&n, A), (Cue::Restarted, Some(Who::Partner), None));
    let mut g = at(3);
    for (r, a) in bell_script().into_iter().take(9) {
        ok(&mut g, r, a);
    }
    let n = ok(&mut g, A, Action::Hang { end: 1 });
    let rang = Observation { cue: Cue::Rang, who: None, place: None, end: None, post: None, to: None, amount: 100 };
    assert_eq!(n, [Some(Some(rang.clone())), Some(Some(rang))]);
}

#[test]
fn views_carry_no_memory_of_what_was_last_done() {
    // Two histories that reach the same state give the same views, whoever acted last.
    let mut x = at(2);
    ok(&mut x, A, Action::Walk { to: Place::BeamFoot });
    ok(&mut x, B, Action::Walk { to: Place::BeamFoot });
    let mut y = at(2);
    ok(&mut y, B, Action::Walk { to: Place::BeamFoot });
    ok(&mut y, A, Action::Walk { to: Place::BeamFoot });
    assert_eq!((x.view_a(), x.view_b()), (y.view_a(), y.view_b()));
}

/// Regenerates `scenarios.yaml` (JSON is valid YAML) from the scripted climb, with the
/// notice each role is sent after every accepted action.
#[test]
#[ignore]
fn write_scenarios() {
    use serde_json::{json, to_value, Value};
    let frame = |g: &BellTower| {
        let mut f = json!({ "a": to_value(g.view_a()).unwrap(), "b": to_value(g.view_b()).unwrap() });
        if let Some(c) = g.completion() {
            f["completion"] = to_value(c).unwrap();
        }
        f
    };
    let scenario = |name: &str, chamber: u8, script: Vec<(Role, Action)>, reject: Option<(Role, Action, &str)>| {
        let mut g = at(chamber);
        let initial = frame(&g);
        let mut steps = Vec::new();
        if let Some((r, a, code)) = reject {
            steps.push(json!({ "actor": r.as_str(), "action": to_value(a).unwrap(), "reject": code, "expect": frame(&g) }));
        }
        for (n, (r, a)) in script.into_iter().enumerate() {
            let notices = ok(&mut g, r, a);
            let notice = |n: &Notice| match n {
                None => Value::Null,
                Some(None) => json!({}),
                Some(Some(o)) => json!({ "observation": to_value(o).unwrap() }),
            };
            let mut step = json!({
                "actor": r.as_str(),
                "action": to_value(a).unwrap(),
                "expect": frame(&g),
                "notices": { "a": notice(&notices[0]), "b": notice(&notices[1]) },
            });
            if n % 4 == 3 {
                step["recover"] = Value::Bool(true);
            }
            steps.push(step);
        }
        json!({ "name": name, "seed": 7, "config": { "startChamber": chamber }, "initial": initial, "steps": steps })
    };
    let post = ring_post(&at(2));
    let all = json!([
        scenario("The hoist", 1, hoist_script(), Some((A, Action::ThrowOver, "unavailable"))),
        scenario("The traverse", 2, traverse_script(post), None),
        scenario("The bell", 3, bell_script(), None),
    ]);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/scenarios.yaml");
    std::fs::write(path, serde_json::to_string_pretty(&all).unwrap() + "\n").unwrap();
}

