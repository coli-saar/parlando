use parlando_game_sdk::{Observed, Rejection as ActionRejection, Role as PlayerRole};

use super::bijection;
use super::ids::{LimbId, RootId};
use super::mechanics::{apply_set_flow, apply_set_sun, flowered, running, thawed, FlowRejection};
use super::types::{
    GreatTreeAction, GreatTreeCompletion, GreatTreeConfig, GreatTreeView, GreatTreeState,
    LimbView, RootView,
};

/// Root is whichever seat `state.crown_seat` isn't.
fn root_role(state: &GreatTreeState) -> PlayerRole {
    match state.crown_seat.role() {
        PlayerRole::A => PlayerRole::B,
        PlayerRole::B => PlayerRole::A,
    }
}

/// `SetSun` belongs to whichever seat is currently Crown; `SetFlow` to the other seat. Which
/// seat that is comes from `state.crown_seat` (set once at `initial_state` from
/// `GreatTreeConfig::crown_seat`), not a fixed role — see types.rs.
fn role_for_action(state: &GreatTreeState, action: &GreatTreeAction) -> PlayerRole {
    match action {
        GreatTreeAction::SetSun { .. } => state.crown_seat.role(),
        GreatTreeAction::SetFlow { .. } => root_role(state),
    }
}

/// Owns one tree’s seeded arrangement and current gate positions.
pub struct GreatTree {
    state: GreatTreeState,
}

impl GreatTree {
    /// Deals the starting wet limb and the private mapping for this seed.
    fn deal(config: GreatTreeConfig, seed: u64) -> GreatTreeState {
        let (starting_limb, bijection) = bijection::generate(seed);
        let starting_root = bijection[starting_limb.index()];
        let mut limb_water = [false; 5];
        limb_water[starting_limb.index()] = true;
        GreatTreeState {
            crown_seat: config.crown_seat.unwrap_or_default(),
            sun_holds: vec![starting_limb],
            water_holds: vec![starting_root],
            limb_water,
            bijection,
        }
    }

    /// Applies the action only if its actor owns the relevant controls.
    fn apply_action(
        state: &GreatTreeState,
        action: &GreatTreeAction,
        actor: PlayerRole,
    ) -> std::result::Result<GreatTreeState, ActionRejection> {
        if actor != role_for_action(state, action) {
            return Err(ActionRejection::new("wrong_role"));
        }
        match *action {
            GreatTreeAction::SetSun { limb, lit } => Ok(apply_set_sun(state, limb, lit)),
            GreatTreeAction::SetFlow { root, open } => {
                apply_set_flow(state, root, open).map_err(|error| match error {
                    FlowRejection::RootFrozen => ActionRejection::new("root_frozen"),
                })
            }
        }
    }

    /// Projects the corresponding Crown or Root controls from either seat.
    fn view_for(state: &GreatTreeState, role: PlayerRole) -> GreatTreeView {
        if role == state.crown_seat.role() {
            let mut limbs = [LimbView {
                id: LimbId::Spire,
                sun: false,
                water: false,
            }; 5];
            for (i, &limb) in LimbId::ALL.iter().enumerate() {
                limbs[i] = LimbView {
                    id: limb,
                    sun: state.sun_holds.contains(&limb),
                    water: state.limb_water[limb.index()],
                };
            }
            GreatTreeView::Crown { limbs }
        } else {
            let mut roots = [RootView {
                id: RootId::Hand,
                thawed: false,
                running: false,
            }; 5];
            for (i, &root) in RootId::ALL.iter().enumerate() {
                roots[i] = RootView {
                    id: root,
                    thawed: thawed(state, root),
                    running: running(state, root),
                };
            }
            GreatTreeView::Root { roots }
        }
    }

    /// Reports success after at least three limbs flower.
    fn outcome(state: &GreatTreeState) -> Option<GreatTreeCompletion> {
        let flowered_limbs: Vec<LimbId> = LimbId::ALL
            .iter()
            .copied()
            .filter(|&limb| flowered(state, limb))
            .collect();
        if flowered_limbs.len() >= 3 {
            Some(GreatTreeCompletion { flowered_limbs })
        } else {
            None
        }
    }
}

impl parlando_game_sdk::Game for GreatTree {
    type Config = GreatTreeConfig;
    type Action = GreatTreeAction;
    type ViewA<'a> = GreatTreeView;
    type ViewB<'a> = GreatTreeView;
    /// Neither seat ever perceives an action directly; see `step`.
    type ObservationA = ();
    type ObservationB = ();
    type Completion<'a> = GreatTreeCompletion;
    type Metadata<'a> = ();

    /// Deals deterministic state and initializes the session-local projections.
    fn init(config: Self::Config, seed: u64) -> Result<Self, String> {
        Ok(Self {
            state: Self::deal(config, seed),
        })
    }

    /// Validates and applies one operation.
    ///
    /// Visibility rule: no action is observed by either seat, because the game's whole
    /// puzzle is that Crown and Root cannot see which of their partner's controls was used
    /// and must talk to learn the hidden limb-root pairing. Each seat perceives the
    /// consequences of a partner action only through its own view: Crown's `SetSun` thaws
    /// or freezes a root (changing Root's `thawed`/`running` flags) and Root's `SetFlow`
    /// waters or dries a limb (changing Crown's `water` flags). The host therefore notifies
    /// the partner exactly when its view changed, and a no-op partner action reaches nobody.
    fn step(
        &mut self,
        actor: PlayerRole,
        action: Self::Action,
    ) -> Result<Observed<(), ()>, ActionRejection> {
        self.state = Self::apply_action(&self.state, &action, actor)?;
        Ok(Observed::none())
    }

    /// Projects information visible to the first seat.
    fn view_a(&self) -> Self::ViewA<'_> {
        Self::view_for(&self.state, PlayerRole::A)
    }

    /// Projects information visible to the second seat.
    fn view_b(&self) -> Self::ViewB<'_> {
        Self::view_for(&self.state, PlayerRole::B)
    }

    /// Reports the game-defined success outcome when reached.
    fn completion(&self) -> Option<Self::Completion<'_>> {
        Self::outcome(&self.state)
    }
}
#[cfg(test)]
mod tests {
    use super::super::types::CrownSeat;
    use super::*;

    fn config() -> GreatTreeConfig {
        GreatTreeConfig::default()
    }

    /// Creates test state through the public secret-safe initialization contract.
    fn init(config: &GreatTreeConfig, seed: u64) -> GreatTreeState {
        GreatTree::deal(config.clone(), seed)
    }

    #[test]
    fn same_seed_produces_the_same_initial_state() {
        let a = init(&config(), 7);
        let b = init(&config(), 7);
        assert_eq!(a.sun_holds, b.sun_holds);
        assert_eq!(a.water_holds, b.water_holds);
        assert_eq!(a.bijection, b.bijection);
    }

    #[test]
    fn initial_state_has_exactly_one_flowered_limb() {
        let state = init(&config(), 7);
        let flowered_count = LimbId::ALL
            .iter()
            .filter(|&&limb| flowered(&state, limb))
            .count();
        assert_eq!(flowered_count, 1);
    }

    #[test]
    fn crown_cannot_send_set_flow() {
        let state = init(&config(), 1);
        let result = GreatTree::apply_action(
            &state,
            &GreatTreeAction::SetFlow {
                root: RootId::Hand,
                open: true,
            },
            PlayerRole::A,
        );
        assert_eq!(result.unwrap_err().code(), "wrong_role");
    }

    #[test]
    fn root_cannot_send_set_sun() {
        let state = init(&config(), 1);
        let result = GreatTree::apply_action(
            &state,
            &GreatTreeAction::SetSun {
                limb: LimbId::Spire,
                lit: true,
            },
            PlayerRole::B,
        );
        assert_eq!(result.unwrap_err().code(), "wrong_role");
    }

    #[test]
    fn crown_observation_never_contains_the_string_bijection() {
        let state = init(&config(), 1);
        let obs = GreatTree::view_for(&state, PlayerRole::A);
        let json = serde_json::to_string(&obs).unwrap().to_lowercase();
        assert!(!json.contains("bijection"));
        assert!(matches!(obs, GreatTreeView::Crown { .. }));
    }

    #[test]
    fn root_observation_never_contains_limb_data() {
        let state = init(&config(), 1);
        let obs = GreatTree::view_for(&state, PlayerRole::B);
        assert!(matches!(obs, GreatTreeView::Root { .. }));
    }

    #[test]
    fn completion_is_none_below_three_flowered_limbs() {
        let state = init(&config(), 1);
        assert_eq!(GreatTree::outcome(&state), None);
    }

    #[test]
    fn completion_fires_the_instant_a_third_limb_flowers() {
        let mut state = init(&config(), 1);
        // Use the real seeded bijection so this test doesn't hardcode pairings.
        let starting_limb = LimbId::ALL
            .iter()
            .copied()
            .find(|&l| flowered(&state, l))
            .unwrap();
        let others: Vec<LimbId> = LimbId::ALL
            .iter()
            .copied()
            .filter(|&l| l != starting_limb)
            .collect();

        for &limb in &others[0..2] {
            state = apply_set_sun(&state, limb, true);
            let root = state.bijection[limb.index()];
            state = apply_set_flow(&state, root, true).unwrap();
        }

        assert_eq!(GreatTree::outcome(&state).unwrap().flowered_limbs.len(), 3);
    }

    #[test]
    fn default_config_makes_crown_player_a() {
        let state = init(&config(), 1);
        assert!(matches!(
            GreatTree::view_for(&state, PlayerRole::A),
            GreatTreeView::Crown { .. }
        ));
        assert!(matches!(
            GreatTree::view_for(&state, PlayerRole::B),
            GreatTreeView::Root { .. }
        ));
    }

    #[test]
    fn crown_seat_b_swaps_which_player_is_crown() {
        let config = GreatTreeConfig {
            crown_seat: Some(CrownSeat::B),
        };
        let state = init(&config, 1);

        assert!(matches!(
            GreatTree::view_for(&state, PlayerRole::B),
            GreatTreeView::Crown { .. }
        ));
        assert!(matches!(
            GreatTree::view_for(&state, PlayerRole::A),
            GreatTreeView::Root { .. }
        ));

        // SetSun now belongs to B, not A.
        assert_eq!(
            GreatTree::apply_action(
                &state,
                &GreatTreeAction::SetSun {
                    limb: LimbId::Spire,
                    lit: true
                },
                PlayerRole::A,
            )
            .unwrap_err()
            .code(),
            "wrong_role"
        );
        assert!(GreatTree::apply_action(
            &state,
            &GreatTreeAction::SetSun {
                limb: LimbId::Spire,
                lit: true
            },
            PlayerRole::B,
        )
        .is_ok());

        // SetFlow now belongs to A, not B.
        assert_eq!(
            GreatTree::apply_action(
                &state,
                &GreatTreeAction::SetFlow {
                    root: RootId::Hand,
                    open: true
                },
                PlayerRole::B,
            )
            .unwrap_err()
            .code(),
            "wrong_role"
        );
    }

    /// Builds a started game plus the dealt starting limb and an unlit, non-starting limb
    /// together with its paired root, so tests never hardcode the seeded pairing.
    fn started_game(
        crown_seat: Option<CrownSeat>,
    ) -> (GreatTree, LimbId, LimbId, RootId) {
        use parlando_game_sdk::Game;
        let game = GreatTree::init(GreatTreeConfig { crown_seat }, 5).unwrap();
        let starting = game.state.sun_holds[0];
        let other = LimbId::ALL
            .iter()
            .copied()
            .find(|&limb| limb != starting)
            .unwrap();
        let root = game.state.bijection[other.index()];
        (game, starting, other, root)
    }

    /// Returns the Root seat's current `RootView` for `root`.
    fn root_entry(view: GreatTreeView, root: RootId) -> RootView {
        match view {
            GreatTreeView::Root { roots } => roots.into_iter().find(|r| r.id == root).unwrap(),
            GreatTreeView::Crown { .. } => panic!("expected a Root view"),
        }
    }

    /// Returns the Crown seat's current `LimbView` for `limb`.
    fn limb_entry(view: GreatTreeView, limb: LimbId) -> LimbView {
        match view {
            GreatTreeView::Crown { limbs } => limbs.into_iter().find(|l| l.id == limb).unwrap(),
            GreatTreeView::Root { .. } => panic!("expected a Crown view"),
        }
    }

    #[test]
    fn crown_sun_action_is_observed_by_nobody_but_thaws_the_roots_view() {
        use parlando_game_sdk::Game;
        let (mut game, _, limb, root) = started_game(None);
        let root_before = game.view_b();
        assert!(!root_entry(root_before.clone(), root).thawed);

        let observed = game
            .step(PlayerRole::A, GreatTreeAction::SetSun { limb, lit: true })
            .unwrap();

        assert_eq!(observed, Observed::none(), "no seat observes the action");
        let root_after = game.view_b();
        assert_ne!(root_before, root_after, "Root's view carries the consequence");
        assert!(root_entry(root_after, root).thawed);
    }

    #[test]
    fn root_flow_action_is_observed_by_nobody_but_waters_the_crowns_view() {
        use parlando_game_sdk::Game;
        let (mut game, _, limb, root) = started_game(None);
        game.step(PlayerRole::A, GreatTreeAction::SetSun { limb, lit: true })
            .unwrap();
        let crown_before = game.view_a();
        assert!(!limb_entry(crown_before.clone(), limb).water);

        let observed = game
            .step(PlayerRole::B, GreatTreeAction::SetFlow { root, open: true })
            .unwrap();

        assert_eq!(observed, Observed::none(), "no seat observes the action");
        let crown_after = game.view_a();
        assert_ne!(crown_before, crown_after, "Crown's view carries the consequence");
        assert!(limb_entry(crown_after, limb).water);
        assert!(root_entry(game.view_b(), root).running);
    }

    #[test]
    fn crown_removing_sun_dries_the_limb_and_refreezes_the_root_without_an_observation() {
        use parlando_game_sdk::Game;
        let (mut game, starting, _, _) = started_game(None);
        let root = game.state.bijection[starting.index()];
        assert!(root_entry(game.view_b(), root).running);

        let observed = game
            .step(
                PlayerRole::A,
                GreatTreeAction::SetSun {
                    limb: starting,
                    lit: false,
                },
            )
            .unwrap();

        assert_eq!(observed, Observed::none());
        let view = root_entry(game.view_b(), root);
        assert!(!view.thawed && !view.running);
    }

    #[test]
    fn private_noop_actions_leave_the_partners_view_unchanged() {
        use parlando_game_sdk::Game;
        let (mut game, starting, _, _) = started_game(None);
        let starting_root = game.state.bijection[starting.index()];

        // Crown re-lights the already lit starting limb: nothing changes for Root.
        let root_before = game.view_b();
        let observed = game
            .step(
                PlayerRole::A,
                GreatTreeAction::SetSun {
                    limb: starting,
                    lit: true,
                },
            )
            .unwrap();
        assert_eq!(observed, Observed::none());
        assert_eq!(game.view_b(), root_before);

        // Root re-opens the already running starting root: nothing changes for Crown.
        let crown_before = game.view_a();
        let observed = game
            .step(
                PlayerRole::B,
                GreatTreeAction::SetFlow {
                    root: starting_root,
                    open: true,
                },
            )
            .unwrap();
        assert_eq!(observed, Observed::none());
        assert_eq!(game.view_a(), crown_before);
    }

    #[test]
    fn rejected_flow_action_changes_no_view() {
        use parlando_game_sdk::Game;
        let (mut game, _, _, frozen_root) = started_game(None);
        let (crown, root) = (game.view_a(), game.view_b());
        let error = game
            .step(
                PlayerRole::B,
                GreatTreeAction::SetFlow {
                    root: frozen_root,
                    open: true,
                },
            )
            .unwrap_err();
        assert_eq!(error.code(), "root_frozen");
        assert_eq!((game.view_a(), game.view_b()), (crown, root));
    }

    #[test]
    fn visibility_follows_the_seat_that_is_crown() {
        use parlando_game_sdk::Game;
        let (mut game, _, limb, root) = started_game(Some(CrownSeat::B));
        let root_before = game.view_a();
        let observed = game
            .step(PlayerRole::B, GreatTreeAction::SetSun { limb, lit: true })
            .unwrap();
        assert_eq!(observed, Observed::none());
        assert_ne!(game.view_a(), root_before, "seat A is Root and sees the thaw");
        assert!(root_entry(game.view_a(), root).thawed);

        let crown_before = game.view_b();
        let observed = game
            .step(PlayerRole::A, GreatTreeAction::SetFlow { root, open: true })
            .unwrap();
        assert_eq!(observed, Observed::none());
        assert_ne!(game.view_b(), crown_before, "seat B is Crown and sees the water");
    }

    #[test]
    fn crown_seat_config_round_trips_through_yaml_like_the_dashboard_editor() {
        // The admin dashboard's "Game configuration" panel round-trips Game::Config through
        // YAML, not JSON directly — confirm the field name and value survive that path too.
        let yaml = "crownSeat: b\n";
        let config: GreatTreeConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.crown_seat, Some(CrownSeat::B));

        let value = parlando_game_sdk::ComponentValue::from_typed(&serde_json::json!({})).unwrap();
        let bytes = value
            .to_schema_messagepack(&<GreatTreeConfig as parlando_game_sdk::GameValue>::schema())
            .unwrap();
        let empty: GreatTreeConfig = parlando_game_sdk::decode_declared(&bytes).unwrap();
        assert_eq!(
            GreatTree::deal(empty, 1).crown_seat,
            CrownSeat::A,
            "omitted field must default to Crown = A"
        );
    }
}
