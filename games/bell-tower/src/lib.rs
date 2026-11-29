//! The Bell Tower: a cooperative two-player rope game for Parlando.
//!
//! Two players climb a ruined bell tower with one rope and ring the bell at
//! the top. Three chambers each pose a mechanism to build from a few rules:
//! a rope over a beam runs freely and the heavier side goes down, a rope tied
//! to a ring holds any weight, players hang on the rope as counterweights,
//! and an end can be thrown over a beam or to a partner across a gap.
//!
//! This module defines the wire contract shared with the browser client
//! (actions, role views, observations, completion, configuration) and the SDK entry points.
//! The rules themselves live in [`tower`]; the chamber geometry in
//! [`chambers`]; the optional partner policy in `partner`. Roles A and B are symmetric: both see the same kind of view,
//! restricted to what is visible from their own position.

pub mod chambers;
/// The scripted partner policy, compiled into the agent archive and the native tests.
#[cfg(any(feature = "agent-component", test))]
pub mod partner;
pub mod tower;

use parlando_game_sdk::{Game, GameValue, Observed, Rejection, Role};
use serde::Serialize;

/// A position a player, a rope end, or a load can occupy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    /// Chamber 1: the ground floor under the loft hatch.
    Floor,
    /// Chamber 1: the loft above the hatch.
    Loft,
    /// Chamber 2: the stair hall at ground level.
    Hall,
    /// Chamber 2: the ground under the far gallery's beam.
    BeamFoot,
    /// Chamber 2: the half of the gallery reached by the stairs.
    NearGallery,
    /// Chamber 2: the half of the gallery with the belfry door.
    FarGallery,
    /// Chamber 3: the ledge round the open shaft.
    Ledge,
    /// Chamber 3: the bell frame beside the wheel.
    Frame,
}

/// A movable weight that can be tied to a rope end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub enum Load {
    /// About four stone.
    Sandbag,
    /// A crate of spare bell-ropes, about fourteen stone.
    Crate,
}

/// What a rope end is tied to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub enum Tie {
    Sandbag,
    Crate,
    /// The ring in plain view on the far gallery.
    FarRing,
    /// The ring on the outer face of the near railing.
    NearRing,
    /// The ring on the bell wheel's rim.
    Wheel,
}

/// One participant action. Rope ends are numbered 0 (red tag) and 1 (white tag).
///
/// Every action the acting player may take is listed with a label in their
/// view's `actions`; any other action is rejected with `unavailable`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, GameValue)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    /// Walk to a connected place, carrying any ends you hold.
    Walk { to: Place },
    /// Gather the coiled rope lying here.
    PickUp,
    /// Throw the coil you carry over the beam above you.
    ThrowOver,
    /// Throw an end you hold across the gap to your partner.
    ThrowTo { end: u8 },
    /// Take hold of an end while standing; a standing grip pins the end in place.
    Grab { end: u8 },
    /// Hang your weight on an end that runs over the beam.
    Hang { end: u8 },
    /// Put your feet down on the floor or ledge while keeping hold.
    Stand,
    /// Release every end you hold.
    LetGo,
    /// Pull down hard on the end you hold standing.
    Haul,
    /// Tie a load lying here to an end.
    TieLoad { end: u8, load: Load },
    /// Tie an end to the ring here.
    TieRing { end: u8 },
    /// Tie an end round one of the railing posts.
    TiePost { end: u8, post: u8 },
    /// Tie an end to the ring on the bell wheel's rim.
    TieWheel { end: u8 },
    /// Untie whatever an end is tied to.
    Untie { end: u8 },
    /// Pull the whole rope off the beam towards you.
    TakeDown,
    /// Slide down the rope from the top of the beam.
    SlideDown,
    /// Cross the gap hand over hand along a rope tied at both sides.
    Cross,
    /// Try the broken ladder.
    Climb,
    /// Try to jump the gap.
    Jump,
    /// Continue together to the next chamber.
    GoOn,
    /// Put the chamber back as you found it.
    Restart,
}

/// A legal action with its label and the scene object it belongs to.
///
/// `target` names a clickable object: `self`, `ladder`, `beam`, `gap`,
/// `exit`, `wheel`, `ring`, `restart`, `end:0`, `end:1`, `sandbag`,
/// `crate`, `post:<n>`, or `place:<place>`.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
pub struct Choice {
    pub action: Action,
    pub label: String,
    pub target: String,
}

/// The partner as seen from your position.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
pub struct PartnerView {
    pub place: Place,
    /// End the partner hangs on, if any.
    pub hanging: Option<u8>,
    /// Ends the partner holds.
    pub holding: Vec<u8>,
}

/// One visible rope end.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub struct EndView {
    pub end: u8,
    pub place: Place,
    pub tie: Option<Tie>,
    pub held_by_you: bool,
    pub held_by_partner: bool,
}

/// The rope as far as it is visible.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub struct RopeView {
    /// Whether the rope runs over the chamber's beam.
    pub over_beam: bool,
    /// The end raised to the top of the beam, if one is.
    pub up: Option<u8>,
    /// Ends visible from your position.
    pub ends: Vec<EndView>,
}

/// A visible load.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub struct LoadView {
    pub load: Load,
    pub place: Place,
    pub tied_to: Option<u8>,
}

/// The carving or fitting that distinguishes a railing post.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub enum Feature {
    LanternHook,
    CarvedGull,
    IronBand,
}

/// A railing post as seen from your side, listed left to right.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
pub struct PostView {
    /// Stable post number, counted from the stairs end.
    pub index: u8,
    pub feature: Feature,
    /// Whether you can see the ring on this post's outer face.
    pub ring: bool,
}

/// An outcome that leaves no lasting trace in the scene, for the client to animate.
///
/// Lasting changes (a player rising, a load sinking, a knot tied) are visible
/// as differences between successive views and have no cue. A cue reaches a
/// player as an [`Observation`] only if they can perceive where it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub enum Cue {
    /// The rope tightened but the sides balance or the lowered side stays down.
    Taut,
    /// A haul lifted the other side an inch before it sank back.
    Inched,
    /// A haul met an end that is pinned.
    HeldFast,
    /// Nothing weighed on the rising side, so the rope ran off the beam (`end` flew over).
    RanOff,
    /// The bell wheel turned `amount` percent of a swing and settled back to rest.
    Creaked,
    /// The bell rang.
    Rang,
    /// A walk towards `to` ran out of rope; `end` is the end carried.
    RopeShort,
    /// A walk failed because a load is tied to the carried `end`.
    TooHeavy,
    /// A walk failed because the partner also holds the carried `end`.
    Tugged,
    /// A knot round `post` slid off.
    KnotSlipped,
    /// A knot round `post` caught on the hidden ring.
    KnotCaught,
    /// A rung of the broken ladder snapped.
    LadderSnapped,
    /// A player looked at the gap and stepped back.
    Balked,
    /// Both players continued to the next chamber.
    ClimbedOn,
    /// The chamber was put back as it was found.
    Restarted,
}

/// Who caused a cue, relative to the viewer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub enum Who {
    You,
    Partner,
}

/// What one player perceives of one accepted action: a trace-less outcome.
///
/// A player perceives an outcome when they can see (or glimpse) the place it
/// happened, or when it is heard throughout the chamber (`place` is `None`).
/// Both roles receive the same type, with `who` relative to the observer. An
/// action without such an outcome (a walk, a grip, a knot that holds a load)
/// produces no observation for anyone; the partner then learns of it only
/// through a change in their view.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
pub struct Observation {
    pub cue: Cue,
    /// Who caused the outcome, relative to the observer; `None` when nobody did (the bell rang).
    pub who: Option<Who>,
    /// Where it happened; `None` for outcomes heard throughout the chamber.
    pub place: Option<Place>,
    pub end: Option<u8>,
    pub post: Option<u8>,
    /// Destination of a failed walk (`ropeShort`, `tooHeavy`, `tugged`).
    pub to: Option<Place>,
    /// Outcome-specific magnitude, such as the wheel's turn in percent.
    pub amount: u8,
}

/// Everything one player perceives, plus the actions open to them.
///
/// The view is structured so that a client can present it without text:
/// positions, grips, ties and loads are drawn, and cues are animated.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub chamber: u8,
    pub place: Place,
    /// Places you see fully, including your own: people, rope and loads there are shown.
    pub visible: Vec<Place>,
    /// Places you only glimpse: people and rope ends there are shown, loose loads are not.
    pub glimpsed: Vec<Place>,
    pub hanging: Option<u8>,
    pub holding: Vec<u8>,
    /// Present only while the partner is in sight.
    pub partner: Option<PartnerView>,
    pub rope: RopeView,
    pub loads: Vec<LoadView>,
    /// Railing posts, when the railing is in sight, ordered left to right from your side.
    pub posts: Vec<PostView>,
    /// Whether the founder's plaque, which shows that the bell outweighs one
    /// player with the sandbag, is in front of you (only on the bell frame).
    pub plaque: bool,
    /// Legal actions. Labels are for assistive technology and logs, not for display.
    pub actions: Vec<Choice>,
    pub rung: bool,
}

/// Shared result once the bell has rung.
#[derive(Clone, Debug, PartialEq, Serialize, GameValue)]
#[serde(rename_all = "camelCase")]
pub struct Completion {
    pub rung: bool,
    /// Accepted actions across the whole climb.
    pub moves: u32,
    /// Times a chamber was put back to its starting state.
    pub restarts: u32,
}

/// Experiment parameters. The empty configuration `{}` starts at chamber 1.
#[derive(GameValue)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Chamber to start in, 1 to 3, for pilots that skip ahead.
    pub start_chamber: Option<u8>,
}

/// One session of the game.
pub struct BellTower {
    state: tower::Tower,
}

impl Game for BellTower {
    type Config = Config;
    type Action = Action;
    type ViewA<'a> = View;
    type ViewB<'a> = View;
    type ObservationA = Observation;
    type ObservationB = Observation;
    type Completion<'a> = Completion;
    type Metadata<'a> = ();

    /// Deals the seeded railing and places both players at the chosen chamber's entry.
    fn init(config: Config, seed: u64) -> Result<Self, String> {
        let chamber = config.start_chamber.unwrap_or(1);
        if !(1..=3).contains(&chamber) {
            return Err(format!("startChamber must be 1, 2 or 3, not {chamber}"));
        }
        Ok(Self { state: tower::Tower::new(seed, chamber) })
    }

    /// Accepts only actions listed for the actor; rejects without changing anything otherwise.
    ///
    /// Each role observes only a trace-less outcome whose place it can see.
    fn step(&mut self, actor: Role, action: Action) -> Result<Observed<Observation, Observation>, Rejection> {
        self.state.step(actor, action)
    }

    /// Projects what player A perceives.
    fn view_a(&self) -> View {
        self.state.view(Role::A)
    }

    /// Projects what player B perceives.
    fn view_b(&self) -> View {
        self.state.view(Role::B)
    }

    /// Reports success once the bell has tolled.
    fn completion(&self) -> Option<Completion> {
        self.state.completion()
    }
}

// One crate builds two components: the game by default, and the partner
// policy with the `agent-component` feature (see `agent.yaml`).
#[cfg(not(all(feature = "agent-component", target_arch = "wasm32")))]
parlando_game_sdk::export!(BellTower);

#[cfg(all(feature = "agent-component", target_arch = "wasm32"))]
parlando_game_sdk::agent::export_agent!(partner::Partner);

#[cfg(test)]
pub(crate) mod tests;
