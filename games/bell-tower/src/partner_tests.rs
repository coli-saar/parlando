//! Policy tests: two partners climb the whole tower together, the partner
//! follows a human-style post description, adopts the other player's choice
//! of climber, paces itself in live play, and never proposes an illegal
//! action against an erratic player. Every test feeds the policies only the notices
//! the host would send, never an action.

use super::*;
use crate::{BellTower, Config};
use parlando_game_sdk::Game;
use parlando_game_sdk::Role::{A, B};

/// Index of a seat in two-element arrays.
fn ix(role: Role) -> usize {
    usize::from(role == B)
}

/// The role view of `role`.
fn view_of(g: &BellTower, role: Role) -> View {
    if role == A {
        g.view_a()
    } else {
        g.view_b()
    }
}

/// A session with both partners started on their opening views.
fn session(seed: u64, chamber: u8) -> (BellTower, [Partner; 2]) {
    let g = BellTower::init(Config { start_chamber: Some(chamber) }, seed).unwrap();
    let mut agents = [Partner::new(A, Duration::ZERO), Partner::new(B, Duration::ZERO)];
    agents[0].update(g.view_a());
    agents[1].update(g.view_b());
    (g, agents)
}

/// Applies an accepted action and delivers to each partner exactly what the host would send it.
///
/// The actor is always notified; the other seat only when it has an observation or its view
/// changed, so a partner never learns of a change it cannot perceive.
fn commit(g: &mut BellTower, agents: &mut [Partner; 2], role: Role, action: Action) {
    let notices = crate::tests::ok(g, role, action);
    for r in [A, B] {
        if let Some(observation) = notices[ix(r)].clone() {
            agents[ix(r)].observe_transition(observation, view_of(g, r), r == role);
        }
    }
}

/// Alternates decisions between the seats until the bell rings or `turns` run out.
///
/// `relay` may rewrite each message before the other seat receives it, which
/// lets a test stand in for a human speaker.
fn play(
    g: &mut BellTower,
    agents: &mut [Partner; 2],
    turns: usize,
    mut relay: impl FnMut(&BellTower, Role, String) -> String,
) -> Vec<(Role, Action)> {
    let mut log = Vec::new();
    for turn in 0..turns {
        let role = if turn % 2 == 0 { A } else { B };
        let r = agents[ix(role)].respond(RespondReason::Scheduled);
        assert!(r.wakeup.is_none(), "instant pacing never requests a wakeup");
        if let Some(action) = r.action {
            commit(g, agents, role, action);
            log.push((role, action));
        }
        if let Some(text) = r.message {
            let text = relay(g, role, text);
            let other = if role == A { B } else { A };
            agents[ix(other)].observe_message(role, &text);
        }
        if g.completion().is_some() {
            break;
        }
    }
    log
}

#[test]
fn two_partners_ring_the_bell_from_every_chamber() {
    for chamber in 1..=3 {
        for seed in 0..40 {
            let (mut g, mut agents) = session(seed, chamber);
            let log = play(&mut g, &mut agents, 400, |_, _, t| t);
            assert!(g.completion().is_some(), "chamber {chamber}, seed {seed}: no ring after {log:?}");
            assert!(!log.iter().any(|(_, a)| *a == Action::Restart), "seed {seed}: needed a restart");
        }
    }
}

#[test]
fn follows_a_description_in_the_speakers_own_left_to_right() {
    for seed in 0..40 {
        // In the traverse seat A climbs, so seat B waits at the railing for directions.
        let (mut g, mut agents) = session(seed, 2);
        let ring = g.state.ring_post();
        let log = play(&mut g, &mut agents, 400, |g, role, text| {
            if role == A && text.contains("Tie your end round") {
                let posts = g.view_b().posts;
                let f = posts.iter().find(|p| p.index == ring).unwrap().feature;
                // Across the gap the posts run in reverse, so the speaker counts from the other end.
                format!("I can see it! It's the {} post, the {} from the left.", feature_word(f), ordinal(5 - ring))
            } else {
                text
            }
        });
        assert!(g.completion().is_some(), "seed {seed}: no ring after {log:?}");
        let tries = log.iter().filter(|(r, a)| *r == B && matches!(a, Action::TiePost { .. })).count();
        assert_eq!(tries, 1, "seed {seed}: the description named one post");
    }
}

#[test]
fn tries_the_other_reading_when_a_knot_slips() {
    let mut retried = false;
    for seed in 0..40 {
        let (mut g, mut agents) = session(seed, 2);
        let ring = g.state.ring_post();
        let log = play(&mut g, &mut agents, 400, |g, role, text| {
            if role == A && text.contains("Tie your end round") {
                let f = g.view_b().posts.iter().find(|p| p.index == ring).unwrap().feature;
                // The carving alone, which matches two posts for hooks and gulls.
                format!("It's the one with the {}.", feature_word(f))
            } else {
                text
            }
        });
        assert!(g.completion().is_some(), "seed {seed}: no ring after {log:?}");
        let tries = log.iter().filter(|(r, a)| *r == B && matches!(a, Action::TiePost { .. })).count();
        assert!(tries <= 2, "seed {seed}: at most two posts share a carving");
        retried |= tries == 2;
    }
    assert!(retried, "some seed should need the second post");
}

#[test]
fn adopts_the_climber_the_other_player_asks_for() {
    let (_, mut agents) = session(3, 1);
    let a = &mut agents[0];
    assert_eq!(a.climber, Seat::Them, "seat A proposes to anchor the hoist");
    a.respond(RespondReason::SessionStarted);
    a.observe_message(B, "No, you go up, I'll pull you");
    assert_eq!(a.climber, Seat::Me);
    let r = a.respond(RespondReason::AfterObservation);
    assert!(r.message.unwrap().starts_with("All right, I'll go up"));
    a.observe_message(B, "All right then.");
    assert_eq!(a.climber, Seat::Me, "agreement is not a request");
}

#[test]
fn infers_the_climber_from_the_other_players_moves() {
    let (mut g, mut agents) = session(5, 1);
    for action in [Action::PickUp, Action::ThrowOver, Action::Grab { end: 1 }] {
        commit(&mut g, &mut agents, B, action);
    }
    commit(&mut g, &mut agents, B, Action::TieLoad { end: 1, load: Load::Sandbag });
    let a = &mut agents[0];
    assert_eq!(a.climber, Seat::Me, "B tied the sandbag on, so A climbs");
    assert_eq!(a.respond(RespondReason::Scheduled).action, Some(Action::Hang { end: 0 }));
}

#[test]
fn live_pacing_waits_for_the_scene_before_each_move() {
    let g = BellTower::init(Config { start_chamber: None }, 1).unwrap();
    let mut a = Partner::new(A, LIVE_PAUSE);
    a.update(g.view_a());
    let first = a.respond(RespondReason::SessionStarted);
    assert_eq!(first.action, None);
    assert_eq!(first.wakeup, Some(WakeupRequest::After(LIVE_PAUSE)));
    assert!(first.message.is_some(), "the proposal goes out before the pause");
    let idle = a.respond(RespondReason::AfterObservation);
    assert_eq!((idle.action, idle.wakeup), (None, None), "a message during the pause does not move early");
    assert_eq!(a.respond(RespondReason::WakeupDue).action, Some(Action::PickUp));
}

#[test]
fn comments_on_what_it_observes_not_on_what_was_done() {
    let (_, mut agents) = session(2, 1);
    let a = &mut agents[0];
    let view = a.view.clone().unwrap();
    let inched = |who| Observation { cue: Cue::Inched, who, place: Some(Place::Floor), end: Some(0), post: None, to: None, amount: 0 };
    a.observe_transition(Some(inched(Some(Who::You))), view.clone(), true);
    assert!(!a.outbox.iter().any(|m| m.contains("Hauling alone")), "its own inch needs no comment");
    a.observe_transition(Some(inched(Some(Who::Partner))), view.clone(), false);
    assert!(a.outbox.iter().any(|m| m.contains("Hauling alone")));
    a.observe_transition(None, view.clone(), false);
    let restarted = Observation { cue: Cue::Restarted, who: Some(Who::You), place: None, end: None, post: None, to: None, amount: 0 };
    a.observe_transition(Some(restarted), view, true);
    assert_eq!(a.since_restart, 0, "its own restart is recognised from the observation");
}

#[test]
fn reads_post_descriptions() {
    assert_eq!(Hint::parse("all right, i'm here"), None);
    assert_eq!(Hint::parse("it's the one with the iron band").unwrap().feature, Some(Feature::IronBand));
    let h = Hint::parse("second from your right").unwrap();
    assert_eq!((h.position, h.frame), (Some((Side::Right, 2)), Some(Frame::Listener)));
    let h = Hint::parse("the left gull").unwrap();
    assert_eq!((h.feature, h.position), (Some(Feature::CarvedGull), Some((Side::Left, 0))));
}

#[test]
fn never_proposes_an_illegal_action_against_an_erratic_player() {
    for seed in 0..30u64 {
        let (mut g, mut agents) = session(seed, 1 + (seed % 3) as u8);
        let mut rng = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for turn in 0..300 {
            if g.completion().is_some() {
                break;
            }
            if turn % 2 == 0 {
                if let Some(action) = agents[0].respond(RespondReason::Scheduled).action {
                    commit(&mut g, &mut agents, A, action);
                }
            } else {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                // Mostly sensible: half the time B also follows its own partner policy.
                let action = if rng % 2 == 0 {
                    agents[1].respond(RespondReason::Scheduled).action
                } else {
                    let options = g.view_b().actions;
                    let pick = options[(rng >> 8) as usize % options.len()].action;
                    (pick != Action::Restart).then_some(pick)
                };
                if let Some(action) = action {
                    commit(&mut g, &mut agents, B, action);
                }
            }
        }
    }
}
