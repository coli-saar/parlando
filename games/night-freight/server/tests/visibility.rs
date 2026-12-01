//! What each role perceives of the other's actions.
//!
//! Night Freight reports no observations: a role learns of its partner's
//! action only when its own view changes. The host notifies the actor after
//! every accepted action and the partner only if the partner's view changed
//! (or the game returned an observation, which this game never does). These
//! tests apply that rule to every kind of action:
//!
//! * a note edit is private: the partner's view stays equal and it is sent
//!   nothing, except that an edit withdraws the actor's own readiness, which is
//!   public;
//! * readiness, replay and continue flags are public through [`Pair`];
//! * the joint run, the end of a replay and the end of a scenario reach both
//!   views through the phase.

use parlando_game_sdk::{Game, Role};
use parlando_night_freight::notes::NoteEdit;
use parlando_night_freight::plan::{LoadFilter, Op};
use parlando_night_freight::world::CarKind;
use parlando_night_freight::{Action, Config, NightFreight, Phase};
use serde_json::Value;

/// Freight is seat A and Routing seat B.
const FREIGHT: Role = Role::A;
const ROUTING: Role = Role::B;

/// What the host sends one role after an accepted action.
#[derive(Debug, PartialEq)]
struct Sent {
    /// The role's view differs from before the action.
    view_changed: bool,
    /// The game reported an observation for the role.
    observation: bool,
}

impl Sent {
    /// Whether the host notifies a role that did not act (the host's rule).
    fn notifies_partner(&self) -> bool {
        self.observation || self.view_changed
    }
}

/// A tutorial session with a one-run budget, so one replay ends the scenario.
fn game() -> NightFreight {
    NightFreight::init(
        Config {
            scenarios: Some(vec!["tutorial".into()]),
            freight_seat: None,
            max_runs: Some(1),
        },
        1,
    )
    .unwrap()
}

/// The role's view as JSON.
fn view(game: &NightFreight, who: Role) -> Value {
    serde_json::to_value(if who == Role::A {
        game.view_a()
    } else {
        game.view_b()
    })
    .unwrap()
}

/// Applies an accepted action and reports what `who`'s partner is sent.
fn act(game: &mut NightFreight, who: Role, action: Action) -> Sent {
    let partner = if who == Role::A { Role::B } else { Role::A };
    let before = view(game, partner);
    let observed = game
        .step(who, action)
        .unwrap_or_else(|r| panic!("rejected: {}", r.code()));
    assert!(observed.a.is_none() && observed.b.is_none());
    Sent {
        view_changed: view(game, partner) != before,
        observation: false,
    }
}

/// A harmless edit of the actor's own notes: a trip for Routing, a job for Freight.
fn edit(who: Role, hour: u8) -> Action {
    let edit = if who == FREIGHT {
        NoteEdit::AddJob {
            engine: "E1".into(),
            station: "corning".into(),
            hour,
            op: Op::Couple { kind: CarKind::Boxcar, load: LoadFilter::Any, count: 1 },
        }
    } else {
        NoteEdit::AddTrip { engine: "E1".into(), depart: hour, to: "dansville".into() }
    };
    Action::Edit { edit }
}

/// An edit while not ready leaves the partner's view unchanged: the partner is
/// sent nothing. This holds for both roles.
#[test]
fn private_edits_are_invisible_to_the_partner() {
    for who in [FREIGHT, ROUTING] {
        let mut g = game();
        let own_before = view(&g, who);
        let sent = act(&mut g, who, edit(who, 3));
        assert!(!sent.notifies_partner(), "{who:?} edit reached the partner");
        assert_ne!(view(&g, who), own_before, "the actor's notes changed");
    }
}

/// While the partner is ready, my edits still reach no one; and a ready player's
/// own edit withdraws readiness, which the partner sees as the only change.
#[test]
fn edits_by_the_partner_leave_my_readiness_view_alone() {
    let mut g = game();
    act(&mut g, FREIGHT, Action::SetReady { ready: true });
    let sent = act(&mut g, ROUTING, edit(ROUTING, 3));
    assert!(!sent.notifies_partner());
}

/// An edit that withdraws the actor's readiness changes exactly the partner's
/// `ready.partner` flag, and nothing else in the partner's view.
#[test]
fn an_edit_withdrawing_readiness_changes_only_the_ready_flag() {
    let mut g = game();
    act(&mut g, FREIGHT, Action::SetReady { ready: true });
    let before = view(&g, ROUTING);
    assert_eq!(before["ready"]["partner"], true);
    let sent = act(&mut g, FREIGHT, edit(FREIGHT, 3));
    assert!(sent.view_changed && sent.notifies_partner());
    let mut after = view(&g, ROUTING);
    assert_eq!(after["ready"]["partner"], false);
    after["ready"]["partner"] = Value::Bool(true);
    assert_eq!(after, before, "no other part of the view changed");
}

/// Readiness is public: setting and withdrawing it reaches the partner's view.
#[test]
fn readiness_is_visible_to_the_partner() {
    let mut g = game();
    assert!(act(&mut g, FREIGHT, Action::SetReady { ready: true }).notifies_partner());
    assert_eq!(view(&g, ROUTING)["ready"]["partner"], true);
    assert!(act(&mut g, FREIGHT, Action::SetReady { ready: false }).notifies_partner());
    assert_eq!(view(&g, ROUTING)["ready"]["partner"], false);
}

/// The second *Ready* starts the joint run; the partner's view moves to the
/// replay with the shared film.
#[test]
fn the_joint_run_reaches_both_roles() {
    let mut g = game();
    act(&mut g, FREIGHT, Action::SetReady { ready: true });
    let sent = act(&mut g, ROUTING, Action::SetReady { ready: true });
    assert!(sent.notifies_partner());
    for who in [FREIGHT, ROUTING] {
        let v = view(&g, who);
        assert_eq!(v["phase"], "replaying");
        assert!(!v["last_run"].is_null());
    }
}

/// Replay acknowledgements are public; the second one ends the replay for both.
#[test]
fn replay_acknowledgements_reach_the_partner() {
    let mut g = game();
    act(&mut g, FREIGHT, Action::SetReady { ready: true });
    act(&mut g, ROUTING, Action::SetReady { ready: true });
    assert!(act(&mut g, FREIGHT, Action::ReplayFinished).notifies_partner());
    assert_eq!(view(&g, ROUTING)["replay_finished"]["partner"], true);
    assert!(act(&mut g, ROUTING, Action::ReplayFinished).notifies_partner());
    assert_eq!(g.view_a().phase, Phase::ScenarioDone);
    assert_eq!(g.view_b().phase, Phase::ScenarioDone);
}

/// Continue acknowledgements are public; the second one ends the session for both.
#[test]
fn continue_acknowledgements_reach_the_partner() {
    let mut g = game();
    act(&mut g, FREIGHT, Action::SetReady { ready: true });
    act(&mut g, ROUTING, Action::SetReady { ready: true });
    act(&mut g, FREIGHT, Action::ReplayFinished);
    act(&mut g, ROUTING, Action::ReplayFinished);
    assert!(act(&mut g, ROUTING, Action::Continue).notifies_partner());
    assert_eq!(view(&g, FREIGHT)["continue"]["partner"], true);
    assert!(act(&mut g, FREIGHT, Action::Continue).notifies_partner());
    assert_eq!(g.view_a().phase, Phase::Finished);
    assert_eq!(g.view_b().phase, Phase::Finished);
}
