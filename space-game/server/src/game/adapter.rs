use parlando_game_sdk::{Observed, Rejection as ActionRejection, Role as PlayerRole};
use serde::{Deserialize, Serialize};

use super::state_engine::{
    apply_action, available_actions, derive_systems, initial_state, validate_action, Applied,
    FilteredKnowledge, SpaceAction, SpaceCompletion, SpaceGameState, SpaceObservation, SpaceView,
};

/// Game-owned configuration; Space Game currently has no configurable mechanics.
#[derive(Clone, Debug, Default, Deserialize, Serialize, parlando_game_sdk::GameValue)]
#[serde(deny_unknown_fields)]
pub struct SpaceGameConfig {}

/// Owns the authoritative Space Game state for one session.
pub struct SpaceGame {
    state: SpaceGameState,
}

impl SpaceGame {
    /// Rejects unauthorized or unavailable commands before applying them.
    fn apply_action(
        state: &SpaceGameState,
        action: &SpaceAction,
        actor: PlayerRole,
    ) -> std::result::Result<Applied, ActionRejection> {
        validate_action(state, action, actor.as_str()).map_err(|error| {
            let code = if action.player() != actor.as_str() {
                "wrong_role"
            } else {
                "action_unavailable"
            };
            debug_assert!(!error.to_string().is_empty());
            ActionRejection::new(code)
        })?;
        Ok(apply_action(state, action))
    }

    /// Projects the same controls as the rules engine and only this seat’s private knowledge.
    pub(crate) fn view(state: &SpaceGameState, player: PlayerRole) -> SpaceView {
        SpaceView {
            players: state.players.clone(),
            fuses: state.fuses.clone(),
            breakers: state.breakers.clone(),
            valves: state.valves.clone(),
            override_held: state.override_held,
            battery: state.battery.clone(),
            relay: state.relay.clone(),
            pressure_drained: state.pressure_drained,
            oxygen_fan_tripped: state.oxygen_fan_tripped,
            beacon_launched: state.beacon_launched,
            role: player.as_str().to_string(),
            systems: derive_systems(state),
            knowledge: FilteredKnowledge {
                a: if player == PlayerRole::A {
                    state.knowledge.a.clone()
                } else {
                    vec![]
                },
                b: if player == PlayerRole::B {
                    state.knowledge.b.clone()
                } else {
                    vec![]
                },
            },
            private_knowledge: if player == PlayerRole::A {
                state.knowledge.a.clone()
            } else {
                state.knowledge.b.clone()
            },
            actions: available_actions(state, player.as_str()),
        }
    }

    /// Reports a launched beacon as the terminal outcome.
    pub(crate) fn outcome(state: &SpaceGameState) -> Option<SpaceCompletion> {
        state.beacon_launched.then(|| SpaceCompletion {
            beacon_launched: state.beacon_launched,
            systems: derive_systems(state),
        })
    }
}

impl parlando_game_sdk::Game for SpaceGame {
    type Config = SpaceGameConfig;
    type Action = SpaceAction;
    type ViewA<'a> = SpaceView;
    type ViewB<'a> = SpaceView;
    type ObservationA = SpaceObservation;
    type ObservationB = SpaceObservation;
    type Completion<'a> = SpaceCompletion;
    type Metadata<'a> = ();

    /// Deals deterministic state and initializes the session-local projections.
    fn init(_config: Self::Config, _seed: u64) -> Result<Self, String> {
        Ok(Self {
            state: initial_state(),
        })
    }

    /// Validates and applies one operation.
    ///
    /// Both players watch the whole station, so both observe the flashes the operation
    /// caused. An operation that visibly changed nothing gives neither seat an observation.
    /// A private clue appears only in the view of the seat that learned it, so an
    /// operation that merely teaches one player something leaves the other uninformed.
    fn step(
        &mut self,
        actor: PlayerRole,
        action: Self::Action,
    ) -> Result<Observed<SpaceObservation, SpaceObservation>, ActionRejection> {
        let applied = Self::apply_action(&self.state, &action, actor)?;
        self.state = applied.state;
        if applied.effects.is_empty() {
            return Ok(Observed::none());
        }
        let seen = SpaceObservation {
            effects: applied.effects,
        };
        Ok(Observed::none().with_a(seen.clone()).with_b(seen))
    }

    /// Projects information visible to the first seat.
    fn view_a(&self) -> Self::ViewA<'_> {
        Self::view(&self.state, PlayerRole::A)
    }

    /// Projects information visible to the second seat.
    fn view_b(&self) -> Self::ViewB<'_> {
        Self::view(&self.state, PlayerRole::B)
    }

    /// Reports the game-defined success outcome when reached.
    fn completion(&self) -> Option<Self::Completion<'_>> {
        Self::outcome(&self.state)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::level::{room_at_position, Position};
    use parlando_game_sdk::Game;

    /// What the host sends one seat about an accepted action: nothing, or a notice that
    /// carries the seat's observation if the game gave it one.
    type Notice = Option<Option<SpaceObservation>>;

    /// Starts a fresh session.
    fn session() -> SpaceGame {
        SpaceGame::init(SpaceGameConfig {}, 0).unwrap()
    }

    /// Puts a player on a tile, as walking there would.
    fn stand(game: &mut SpaceGame, role: PlayerRole, x: i64, y: i64) {
        let position = Position { x, y };
        let player = if role == PlayerRole::A {
            &mut game.state.players.a
        } else {
            &mut game.state.players.b
        };
        player.position = position;
        player.room = room_at_position(position).unwrap().to_string();
    }

    /// Applies an accepted action and returns the notices as `[A, B]` under the host's rule:
    /// the actor is always notified, the other seat only with an observation or a changed view.
    fn act(game: &mut SpaceGame, actor: PlayerRole, action: SpaceAction) -> [Notice; 2] {
        let other = if actor == PlayerRole::A {
            PlayerRole::B
        } else {
            PlayerRole::A
        };
        let json = |game: &SpaceGame, role| serde_json::to_value(SpaceGame::view(&game.state, role)).unwrap();
        let before = json(game, other);
        let seen = game.step(actor, action).expect("the action is accepted");
        let changed = json(game, other) != before;
        let notice = |role: PlayerRole, observation: Option<SpaceObservation>| {
            (role == actor || observation.is_some() || changed).then_some(observation)
        };
        [notice(PlayerRole::A, seen.a), notice(PlayerRole::B, seen.b)]
    }

    /// An observation of the given effects.
    fn flashes(effects: &[&str]) -> Notice {
        Some(Some(SpaceObservation {
            effects: effects.iter().map(|e| e.to_string()).collect(),
        }))
    }

    /// Builds a move action.
    fn walk(player: &str, direction: &str) -> SpaceAction {
        SpaceAction::MoveStep {
            player: player.into(),
            direction: direction.into(),
        }
    }

    /// Confirms the dashboard cannot save game-owned keys that Space Game would ignore.
    #[test]
    fn game_configuration_rejects_unknown_options() {
        let _: SpaceGameConfig = serde_json::from_value(serde_json::json!({})).unwrap();
        assert!(
            serde_json::from_value::<SpaceGameConfig>(serde_json::json!({"difficulty": 2}))
                .is_err()
        );
    }

    /// Operating a device is seen by both players as the same flashes, whoever operates it.
    #[test]
    fn operated_devices_flash_for_both_seats() {
        let mut game = session();
        stand(&mut game, PlayerRole::A, 1, 1);
        let blue = SpaceAction::ToggleFuse { player: "A".into(), color: "blue".into() };
        let want = flashes(&["device:fuse-blue", "room:power"]);
        assert_eq!(act(&mut game, PlayerRole::A, blue), [want.clone(), want.clone()]);

        stand(&mut game, PlayerRole::B, 1, 3);
        let main = SpaceAction::ToggleBreaker { player: "B".into(), breaker: "main".into() };
        let seen = act(&mut game, PlayerRole::B, main);
        assert_eq!(seen[0], seen[1], "both seats observe the same effects");
        assert!(matches!(&seen[0], Some(Some(o)) if o.effects[0] == "device:breaker-main"));
    }

    /// Valves, the bypass and the relay each flash their device and room for both seats.
    #[test]
    fn valves_bypass_and_relay_flash_for_both_seats() {
        let mut game = session();
        stand(&mut game, PlayerRole::B, 8, 5);
        let valve = SpaceAction::SetValve { player: "B".into(), valve: "A".into(), open: true };
        let want = flashes(&["device:valve-a", "room:valve"]);
        assert_eq!(act(&mut game, PlayerRole::B, valve), [want.clone(), want]);

        stand(&mut game, PlayerRole::A, 5, 2);
        let hold = SpaceAction::HoldOverride { player: "A".into(), held: true };
        let want = flashes(&["device:bypass", "room:junction"]);
        assert_eq!(act(&mut game, PlayerRole::A, hold), [want.clone(), want]);

        stand(&mut game, PlayerRole::A, 9, 8);
        let relay = SpaceAction::CycleRelay { player: "A".into() };
        let want = flashes(&["device:relay", "room:signal"]);
        assert_eq!(act(&mut game, PlayerRole::A, relay), [want.clone(), want]);
    }

    /// A system changing state adds its room to the flashes both seats observe.
    #[test]
    fn a_system_coming_online_adds_its_room_flash() {
        let mut game = session();
        stand(&mut game, PlayerRole::A, 1, 1);
        act(&mut game, PlayerRole::A, SpaceAction::ToggleFuse { player: "A".into(), color: "blue".into() });
        stand(&mut game, PlayerRole::A, 1, 3);
        let main = SpaceAction::ToggleBreaker { player: "A".into(), breaker: "main".into() };
        let want = flashes(&["device:breaker-main", "room:power"]);
        assert_eq!(act(&mut game, PlayerRole::A, main), [want.clone(), want.clone()]);
        stand(&mut game, PlayerRole::A, 2, 1);
        let yellow = SpaceAction::ToggleFuse { player: "A".into(), color: "yellow".into() };
        let seen = act(&mut game, PlayerRole::A, yellow);
        assert_eq!(seen[0], seen[1]);
        assert!(matches!(&seen[0], Some(Some(o)) if o.effects.contains(&"room:power".to_string())));
    }

    /// Walking leaves no trace-less outcome: the partner is told only through its changed view.
    #[test]
    fn walking_is_seen_in_the_partners_view_without_an_observation() {
        let mut game = session();
        let seen = act(&mut game, PlayerRole::A, walk("A", "right"));
        assert_eq!(seen, [Some(None), Some(None)]);
        let b_view = SpaceGame::view(&game.state, PlayerRole::B);
        assert_eq!(b_view.players.a.position, Position { x: 3, y: 2 });
    }

    /// A step into a wall changes nothing, so the partner receives no notice at all.
    #[test]
    fn a_blocked_step_notifies_only_the_walker() {
        let mut game = session();
        stand(&mut game, PlayerRole::A, 1, 1);
        let seen = act(&mut game, PlayerRole::A, walk("A", "up"));
        assert_eq!(seen, [Some(None), None]);
    }

    /// A clue learned at a sealed hatch is private: the other seat is not notified.
    #[test]
    fn a_private_clue_leaves_the_partners_view_and_notices_unchanged() {
        let mut game = session();
        stand(&mut game, PlayerRole::B, 6, 7);
        let seen = act(&mut game, PlayerRole::B, walk("B", "down"));
        assert_eq!(seen, [None, Some(None)], "only B, whose view gained the clue, is notified");
        assert!(SpaceGame::view(&game.state, PlayerRole::B)
            .private_knowledge
            .iter()
            .any(|clue| clue.contains("airlock hatch")));
        assert!(SpaceGame::view(&game.state, PlayerRole::A)
            .knowledge
            .b
            .is_empty());
    }

    /// A failed charge attempt only teaches the actor something, so the partner hears nothing.
    #[test]
    fn a_failed_charge_attempt_is_private() {
        let mut game = session();
        stand(&mut game, PlayerRole::A, 5, 5);
        let before = SpaceGame::view(&game.state, PlayerRole::B).knowledge.b;
        let seen = act(&mut game, PlayerRole::A, SpaceAction::ChargeBattery { player: "A".into() });
        assert_eq!(seen, [Some(None), None]);
        assert_eq!(SpaceGame::view(&game.state, PlayerRole::B).knowledge.b, before);
        assert!(SpaceGame::view(&game.state, PlayerRole::A).private_knowledge.len() > 2);
    }

    /// Another player's action can teach a clue to a seat, whose view then changes.
    #[test]
    fn an_action_by_one_seat_can_teach_the_other() {
        let mut game = session();
        game.state.fuses.yellow = true;
        stand(&mut game, PlayerRole::B, 2, 3);
        let aux = SpaceAction::ToggleBreaker { player: "B".into(), breaker: "aux".into() };
        let seen = act(&mut game, PlayerRole::B, aux);
        assert_eq!(seen[0], seen[1], "the flashes are public");
        assert!(SpaceGame::view(&game.state, PlayerRole::A)
            .private_knowledge
            .iter()
            .any(|clue| clue.contains("trip the fan relay")));
    }

    /// Charging and transferring the battery change the shared state without any flash.
    #[test]
    fn battery_work_reaches_the_partner_through_the_view() {
        let mut game = session();
        game.state.fuses.blue = true;
        game.state.fuses.yellow = true;
        game.state.breakers.main = true;
        game.state.valves.c = true;
        game.state.valves.a = true;
        stand(&mut game, PlayerRole::A, 5, 5);
        let seen = act(&mut game, PlayerRole::A, SpaceAction::ChargeBattery { player: "A".into() });
        assert_eq!(seen, [Some(None), Some(None)]);
        assert!(game.state.battery.charged);
        stand(&mut game, PlayerRole::A, 6, 6);
        let seen = act(&mut game, PlayerRole::A, SpaceAction::MoveBattery { player: "A".into() });
        assert_eq!(seen, [Some(None), Some(None)]);
        assert_eq!(game.state.battery.location, "signal");
    }

    /// An early launch that wastes nothing changes nothing; one that spends the battery is public.
    #[test]
    fn launch_attempts_are_private_unless_they_change_the_station() {
        let mut game = session();
        stand(&mut game, PlayerRole::A, 6, 8);
        let launch = SpaceAction::LaunchBeacon { player: "A".into() };
        assert_eq!(act(&mut game, PlayerRole::A, launch.clone()), [Some(None), None]);
        game.state.battery.location = "signal".into();
        game.state.battery.charged = true;
        assert_eq!(act(&mut game, PlayerRole::A, launch), [Some(None), Some(None)]);
        assert!(game.state.battery.spent);
    }

    /// Launching the beacon ends the session; the partner learns it from the view and completion.
    #[test]
    fn a_successful_launch_completes_the_session() {
        let mut game = session();
        game.state.beacon_launched = false;
        stand(&mut game, PlayerRole::A, 6, 8);
        game.state.fuses.blue = true;
        game.state.fuses.yellow = true;
        game.state.breakers.main = true;
        game.state.valves.a = true;
        game.state.valves.floodgate = true;
        game.state.battery.location = "signal".into();
        game.state.battery.charged = true;
        game.state.relay = "array".into();
        game.state.override_held = true;
        stand(&mut game, PlayerRole::B, 7, 2);
        game.state.players.b.plate_held = true;
        let seen = act(&mut game, PlayerRole::A, SpaceAction::LaunchBeacon { player: "A".into() });
        assert_eq!(seen, [Some(None), Some(None)]);
        assert!(game.completion().is_some());
    }

    /// The view never repeats the last flashes: two states reached differently look the same.
    #[test]
    fn views_do_not_remember_the_last_action() {
        let mut flipped = session();
        stand(&mut flipped, PlayerRole::A, 1, 1);
        let blue = SpaceAction::ToggleFuse { player: "A".into(), color: "blue".into() };
        act(&mut flipped, PlayerRole::A, blue.clone());
        act(&mut flipped, PlayerRole::A, blue);
        stand(&mut flipped, PlayerRole::A, 2, 2);
        let mut fresh = session();
        stand(&mut fresh, PlayerRole::A, 2, 2);
        for role in [PlayerRole::A, PlayerRole::B] {
            assert_eq!(
                serde_json::to_value(SpaceGame::view(&flipped.state, role)).unwrap(),
                serde_json::to_value(SpaceGame::view(&fresh.state, role)).unwrap()
            );
        }
    }
}
