//! The rope rules and the per-role projection of the tower.
//!
//! [`Tower`] owns the whole session state: which chamber the players are in,
//! where each player and rope end is, what each end is tied to, and whether
//! the rope runs over the chamber's beam. It remembers no history: an outcome
//! that leaves no lasting trace (a slipped knot, a snapped rung) is a [`Happening`]
//! returned by the action that caused it and perceived as an [`Observation`].
//! The tower receives chamber geometry from [`crate::chambers`] and exposes
//! three operations to the SDK wrapper in `lib.rs`: [`Tower::step`],
//! [`Tower::view`], and [`Tower::completion`].
//!
//! The physics is deliberately discrete. A rope over a beam has a raised end
//! (`up`) or hangs slack with both ends down. After every accepted action
//! [`Tower::settle`] compares the weight hanging on each side: the heavier
//! side goes down unless an end is pinned by a ring or by a standing grip.
//! A lighter side with nothing on it lets the rope run off the beam. An end
//! tied to the bell wheel turns the wheel in proportion to the opposite
//! weight and rings the bell once that weight exceeds the bell's.
//!
//! Every legal action is enumerated by [`Tower::options`]; `step` rejects
//! anything else before mutating state, so the host may reuse the instance
//! after a rejection. No randomness is drawn after construction.
//!
//! What a player perceives of an action is decided in one place,
//! [`Tower::perceive`]. Lasting changes are perceived through the view alone.
//! A trace-less outcome is perceived by a player who can see where it happened,
//! or by everybody when it is heard throughout the chamber. Actions without
//! such an outcome (walking, gripping, tying a load) give nobody an observation:
//! the partner learns of them only if its view changes.

use crate::chambers::{layout, name, Layout, Sight, BELL, CRATE, PLAYER, ROPE, SANDBAG};
use crate::{
    Action, Choice, Completion, Cue, EndView, Feature, Load, LoadView, Observation, PartnerView,
    Place, PostView, RopeView, Tie, View, Who,
};
use parlando_game_sdk::{Observed, Rejection, Role};

/// Post features. Each appears on more than one post except the last.
const FEATURES: [Feature; 3] = [Feature::LanternHook, Feature::CarvedGull, Feature::IronBand];
/// Feature of each railing post before shuffling.
const POST_FEATURES: [u8; 5] = [0, 0, 1, 1, 2];

/// Seat index of a role: A is 0, B is 1.
fn seat(role: Role) -> usize {
    match role {
        Role::A => 0,
        Role::B => 1,
    }
}

/// The role of the other seat.
fn partner_of(role: Role) -> Role {
    match role {
        Role::A => Role::B,
        Role::B => Role::A,
    }
}

/// Spoken name of a rope end.
fn end_name(end: u8) -> &'static str {
    if end == 0 {
        "the red end"
    } else {
        "the white end"
    }
}

/// Load slot index, used for the lying-place table.
fn slot(load: Load) -> usize {
    match load {
        Load::Sandbag => 0,
        Load::Crate => 1,
    }
}

/// Tie variant for a load.
fn load_tie(load: Load) -> Tie {
    match load {
        Load::Sandbag => Tie::Sandbag,
        Load::Crate => Tie::Crate,
    }
}

/// Load carried by a tie, if the tie is a load rather than a fixture.
fn tied_load(tie: Option<Tie>) -> Option<Load> {
    match tie {
        Some(Tie::Sandbag) => Some(Load::Sandbag),
        Some(Tie::Crate) => Some(Load::Crate),
        _ => None,
    }
}

/// Short spoken name of a load.
fn load_name(load: Load) -> &'static str {
    match load {
        Load::Sandbag => "the sandbag",
        Load::Crate => "the crate",
    }
}

/// Weight of a load in stone.
fn load_weight(load: Load) -> u8 {
    match load {
        Load::Sandbag => SANDBAG,
        Load::Crate => CRATE,
    }
}

/// Wire name of a place for client targets.
fn place_key(place: Place) -> &'static str {
    match place {
        Place::Floor => "floor",
        Place::Loft => "loft",
        Place::Hall => "hall",
        Place::BeamFoot => "beamFoot",
        Place::NearGallery => "nearGallery",
        Place::FarGallery => "farGallery",
        Place::Ledge => "ledge",
        Place::Frame => "frame",
    }
}

/// Spoken name of a railing post feature, used in action labels.
fn feature_name(feature: Feature) -> &'static str {
    match feature {
        Feature::LanternHook => "lantern hook",
        Feature::CarvedGull => "carved gull",
        Feature::IronBand => "iron band",
    }
}

/// Splitmix64 step; the only source of seeded variation.
fn mix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Builds the outcome of an action; `to` is only set for failed walks.
fn happening(cue: Cue, actor: Option<Role>, place: Option<Place>, end: Option<u8>, post: Option<u8>, amount: u8) -> Happening {
    Happening { cue, actor, place, end, post, to: None, amount }
}

/// Where a player stands and which end, if any, carries their weight.
#[derive(Clone, Debug)]
struct Player {
    at: Place,
    hanging: Option<u8>,
}

/// One rope end: its place, who grips it, and what it is tied to.
#[derive(Clone, Debug)]
struct End {
    at: Place,
    holders: [bool; 2],
    tie: Option<Tie>,
}

/// An outcome of one accepted action that leaves no lasting trace in the state.
///
/// It exists only between [`Tower::apply`] and [`Tower::perceive`]; nothing
/// keeps it afterwards, so state never remembers what was last done.
#[derive(Clone, Debug)]
struct Happening {
    cue: Cue,
    actor: Option<Role>,
    place: Option<Place>,
    end: Option<u8>,
    post: Option<u8>,
    /// Intended destination of a walk that failed.
    to: Option<Place>,
    amount: u8,
}

/// The complete session state.
#[derive(Clone, Debug)]
pub struct Tower {
    chamber: u8,
    /// Feature index of each railing post, counted from the stairs end.
    posts: [u8; 5],
    /// The post whose outer face carries the near ring.
    ring_post: u8,
    players: [Player; 2],
    ends: [End; 2],
    /// Whether the rope runs over the chamber's beam.
    over: bool,
    /// The raised end while the rope is over the beam; `None` means slack.
    up: Option<u8>,
    /// Lying place of each load; `None` when tied to an end or absent.
    loads: [Option<Place>; 2],
    rung: bool,
    moves: u32,
    restarts: u32,
}

impl Tower {
    /// Deals the railing from the seed and enters `chamber`.
    pub fn new(seed: u64, chamber: u8) -> Self {
        let mut rng = seed;
        let mut posts = POST_FEATURES;
        for i in (1..posts.len()).rev() {
            let j = (mix(&mut rng) % (i as u64 + 1)) as usize;
            posts.swap(i, j);
        }
        let ring_post = (mix(&mut rng) % posts.len() as u64) as u8;
        let spot = Player { at: Place::Floor, hanging: None };
        let end = End { at: Place::Floor, holders: [false; 2], tie: None };
        let mut tower = Self {
            chamber,
            posts,
            ring_post,
            players: [spot.clone(), spot],
            ends: [end.clone(), end],
            over: false,
            up: None,
            loads: [None; 2],
            rung: false,
            moves: 0,
            restarts: 0,
        };
        tower.enter(chamber);
        tower
    }

    /// Puts both players, the coiled rope and the chamber's loads at their starting places.
    fn enter(&mut self, chamber: u8) {
        self.chamber = chamber;
        let lay = layout(chamber);
        for p in &mut self.players {
            *p = Player { at: lay.entry, hanging: None };
        }
        for e in &mut self.ends {
            *e = End { at: lay.entry, holders: [false; 2], tie: None };
        }
        self.over = false;
        self.up = None;
        self.loads = [None; 2];
        for (load, place) in lay.loads {
            self.loads[slot(*load)] = Some(*place);
        }
    }

    /// Geometry of the current chamber.
    fn lay(&self) -> &'static Layout {
        layout(self.chamber)
    }

    /// Ends held by a player, in end order.
    fn held(&self, role: Role) -> Vec<u8> {
        (0..2).filter(|&e| self.ends[e as usize].holders[seat(role)]).collect()
    }

    /// Whether an end has neither grip nor tie.
    fn free(&self, end: u8) -> bool {
        let e = &self.ends[end as usize];
        e.holders == [false; 2] && e.tie.is_none()
    }

    /// Whether an end is tied to a fixture rather than a load.
    fn anchored(&self, end: u8) -> bool {
        matches!(
            self.ends[end as usize].tie,
            Some(Tie::FarRing | Tie::NearRing | Tie::Wheel)
        )
    }

    /// Whether an end is held still by a fixture or a standing grip, ignoring `except`'s grip.
    fn pinned(&self, end: u8, except: Option<Role>) -> bool {
        self.anchored(end)
            || [Role::A, Role::B].into_iter().any(|r| {
                Some(r) != except
                    && self.ends[end as usize].holders[seat(r)]
                    && self.players[seat(r)].hanging != Some(end)
            })
    }

    /// Weight pulling an end down: its hangers and any tied load.
    fn weight(&self, end: u8) -> u8 {
        let hangers = self.players.iter().filter(|p| p.hanging == Some(end)).count() as u8;
        hangers * PLAYER + tied_load(self.ends[end as usize].tie).map_or(0, load_weight)
    }

    /// Rope needed if the ends were at `at`, given the beam routing.
    fn rope_needed(&self, at: [Place; 2]) -> u8 {
        let lay = self.lay();
        match (&lay.beam, self.over) {
            (Some(beam), true) => (0..2u8)
                .map(|e| {
                    let place = at[e as usize];
                    if self.up == Some(e) {
                        lay.distance(beam.top, place)
                    } else {
                        beam.height.saturating_add(lay.distance(beam.bottom, place))
                    }
                })
                .fold(0u8, u8::saturating_add),
            _ => lay.distance(at[0], at[1]),
        }
    }

    /// Whether the rope is tied to both gap rings, making a span to cross.
    fn spanned(&self) -> bool {
        !self.over
            && self.ends.iter().any(|e| e.tie == Some(Tie::FarRing))
            && self.ends.iter().any(|e| e.tie == Some(Tie::NearRing))
    }

    /// Every action open to `role`, with labels and click targets.
    pub fn options(&self, role: Role) -> Vec<Choice> {
        let mut out = Vec::new();
        if self.rung {
            return out;
        }
        let i = seat(role);
        let me = &self.players[i];
        let them = &self.players[1 - i];
        let lay = self.lay();
        let mine = self.held(role);
        let standing = me.hanging.is_none();
        let mut push = |action: Action, label: String, target: String| {
            out.push(Choice { action, label, target });
        };
        let end_target = |e: u8| format!("end:{e}");

        if standing {
            for (to, label) in lay.walks_from(me.at) {
                push(Action::Walk { to }, label.into(), format!("place:{}", place_key(to)));
            }
        }
        if !self.over
            && standing
            && self.ends.iter().all(|e| e.at == me.at)
            && self.free(0)
            && self.free(1)
        {
            push(Action::PickUp, "Pick up the coiled rope".into(), "rope".into());
        }
        if let Some(beam) = &lay.beam {
            if !self.over && standing && mine.len() == 2 && beam.bottom == me.at {
                push(Action::ThrowOver, "Throw the rope over the beam".into(), "beam".into());
            }
        }
        if !self.over && standing && lay.across(me.at) == Some(them.at) {
            for &e in &mine {
                let mut at = [self.ends[0].at, self.ends[1].at];
                at[e as usize] = them.at;
                if self.rope_needed(at) <= ROPE {
                    push(
                        Action::ThrowTo { end: e },
                        format!("Throw {} across to your partner", end_name(e)),
                        end_target(e),
                    );
                }
            }
        }
        for e in 0..2u8 {
            let end = &self.ends[e as usize];
            if end.at == me.at && standing && !end.holders[i] && !self.anchored(e) {
                push(Action::Grab { end: e }, format!("Take hold of {}", end_name(e)), end_target(e));
            }
        }
        if let Some(beam) = lay.beam.as_ref().filter(|_| self.over && standing) {
            if me.at == beam.bottom || me.at == beam.top {
                for e in 0..2u8 {
                    if self.ends[e as usize].at == me.at && !self.anchored(e) {
                        let label = if me.at == Place::Ledge {
                            format!("Step off the ledge hanging on {}", end_name(e))
                        } else {
                            format!("Hang your weight on {}", end_name(e))
                        };
                        push(Action::Hang { end: e }, label, end_target(e));
                    }
                }
            }
        }
        if let Some(e) = me.hanging {
            let label = if me.at == Place::Ledge {
                "Climb back onto the ledge, keeping hold"
            } else {
                "Put your feet down, keeping hold"
            };
            push(Action::Stand, label.into(), end_target(e));
            push(Action::LetGo, "Let go of the rope".into(), end_target(e));
        } else if !mine.is_empty() {
            let label = if mine.len() == 2 {
                "Put the rope down".to_string()
            } else {
                format!("Let go of {}", end_name(mine[0]))
            };
            push(Action::LetGo, label, end_target(mine[0]));
        }
        if let Some(beam) = &lay.beam {
            if self.over && standing && mine.len() == 1 {
                let e = mine[0];
                if me.at == beam.bottom && self.ends[e as usize].at == beam.bottom && self.up != Some(e) {
                    push(Action::Haul, format!("Haul on {}", end_name(e)), end_target(e));
                }
                if (me.at == beam.bottom || me.at == beam.top) && self.free(1 - e) {
                    push(Action::TakeDown, "Pull the rope off the beam".into(), "beam".into());
                }
            }
            if self.over && standing && mine.is_empty() && me.at == beam.top {
                for e in 0..2u8 {
                    if self.ends[e as usize].at == beam.bottom && self.anchored(1 - e) {
                        push(
                            Action::SlideDown,
                            format!("Slide down {} to {}", end_name(e), name(beam.bottom)),
                            end_target(e),
                        );
                    }
                }
            }
        }
        for e in 0..2u8 {
            let end = &self.ends[e as usize];
            if end.at != me.at {
                continue;
            }
            match end.tie {
                Some(tie) => {
                    let label = match tied_load(Some(tie)) {
                        Some(load) => format!("Untie {} from {}", load_name(load), end_name(e)),
                        None if tie == Tie::Wheel => format!("Untie {} from the wheel", end_name(e)),
                        None => format!("Untie {} from the ring", end_name(e)),
                    };
                    push(Action::Untie { end: e }, label, end_target(e));
                }
                None => {
                    for load in [Load::Sandbag, Load::Crate] {
                        if self.loads[slot(load)] == Some(me.at) {
                            push(
                                Action::TieLoad { end: e, load },
                                format!("Tie {} to {}", load_name(load), end_name(e)),
                                load_name(load).trim_start_matches("the ").into(),
                            );
                        }
                    }
                    if standing && lay.far_ring == Some(me.at) {
                        push(
                            Action::TieRing { end: e },
                            format!("Tie {} to the iron ring", end_name(e)),
                            "ring".into(),
                        );
                    }
                    if standing && lay.railing == Some(me.at) {
                        for (p, f) in self.posts.iter().enumerate() {
                            push(
                                Action::TiePost { end: e, post: p as u8 },
                                format!(
                                    "Tie {} round post {} from the stairs (the {})",
                                    end_name(e),
                                    p + 1,
                                    feature_name(FEATURES[*f as usize])
                                ),
                                format!("post:{p}"),
                            );
                        }
                    }
                    if standing && self.over && lay.wheel == Some(me.at) {
                        push(
                            Action::TieWheel { end: e },
                            format!("Tie {} to the ring on the wheel", end_name(e)),
                            "wheel".into(),
                        );
                    }
                }
            }
        }
        if standing && mine.is_empty() && self.spanned() {
            if let Some(x) = lay.across(me.at) {
                if self.ends.iter().any(|e| e.at == x) && self.ends.iter().any(|e| e.at == me.at) {
                    push(Action::Cross, "Cross the gap hand over hand".into(), "gap".into());
                }
            }
        }
        if standing && lay.ladder == Some(me.at) {
            push(Action::Climb, "Climb the broken ladder".into(), "ladder".into());
        }
        if standing && lay.across(me.at).is_some() {
            push(Action::Jump, "Jump the gap".into(), "gap".into());
        }
        if let Some((exit, label)) = lay.exit {
            let nobody_holds = self.ends.iter().all(|e| e.holders == [false; 2]);
            let nobody_hangs = self.players.iter().all(|p| p.hanging.is_none());
            if me.at == exit && them.at == exit && nobody_holds && nobody_hangs {
                push(Action::GoOn, label.into(), "exit".into());
            }
        }
        push(Action::Restart, "Start this chamber over".into(), "restart".into());
        out
    }

    /// Applies a listed action for `actor`, or rejects it without any change.
    ///
    /// On success each role's observation is whatever [`Tower::perceive`]
    /// grants it of the action's trace-less outcome, if there was one.
    pub fn step(&mut self, actor: Role, action: Action) -> Result<Observed<Observation, Observation>, Rejection> {
        if self.rung {
            return Err(Rejection::new("finished"));
        }
        if !self.options(actor).iter().any(|c| c.action == action) {
            return Err(Rejection::new("unavailable"));
        }
        self.moves += 1;
        let outcome = self.apply(actor, action);
        let mut seen = Observed::none();
        if let Some(h) = outcome {
            seen.a = self.perceive(Role::A, &h);
            seen.b = self.perceive(Role::B, &h);
        }
        Ok(seen)
    }

    /// What `role` perceives of an outcome, judged from where the players stand afterwards.
    ///
    /// An outcome tied to a place is perceived when that place is at least
    /// glimpsed; an outcome without a place is heard throughout the chamber.
    /// `who` is relative to the observer.
    fn perceive(&self, role: Role, h: &Happening) -> Option<Observation> {
        let me = &self.players[seat(role)];
        let in_sight = h.place.is_none_or(|p| self.lay().sight(me.at, p) >= Sight::Glimpse);
        in_sight.then(|| Observation {
            cue: h.cue,
            who: h.actor.map(|r| if r == role { Who::You } else { Who::Partner }),
            place: h.place,
            end: h.end,
            post: h.post,
            to: h.to,
            amount: h.amount,
        })
    }

    /// Carries out an action already known to be listed.
    ///
    /// State changes speak for themselves in the views; only outcomes that
    /// leave no lasting trace (a slipped knot, a snapped rung) are returned.
    fn apply(&mut self, role: Role, action: Action) -> Option<Happening> {
        let i = seat(role);
        let lay = self.lay();
        let here = self.players[i].at;
        let me = Some(role);
        match action {
            Action::Walk { to } => return self.walk(role, to),
            Action::PickUp => {
                for e in &mut self.ends {
                    e.holders[i] = true;
                }
            }
            Action::ThrowOver => {
                self.over = true;
                self.up = None;
                for e in &mut self.ends {
                    e.holders = [false; 2];
                }
            }
            Action::ThrowTo { end } => {
                let there = self.players[1 - i].at;
                let e = &mut self.ends[end as usize];
                e.at = there;
                e.holders = [false; 2];
                e.holders[1 - i] = true;
            }
            Action::Grab { end } => self.ends[end as usize].holders[i] = true,
            Action::Hang { end } => {
                self.ends[end as usize].holders[i] = true;
                self.players[i].hanging = Some(end);
                return self.settle(None);
            }
            Action::Stand => {
                self.players[i].hanging = None;
                return self.settle(None);
            }
            Action::LetGo => {
                for e in &mut self.ends {
                    e.holders[i] = false;
                }
                self.players[i].hanging = None;
                return self.settle(None);
            }
            Action::Haul => {
                let end = self.held(role)[0];
                return self.settle(Some((end, role)));
            }
            Action::TieLoad { end, load } => {
                self.ends[end as usize].tie = Some(load_tie(load));
                self.loads[slot(load)] = None;
                return self.settle(None);
            }
            Action::TieRing { end } => self.tie_fixture(end, Tie::FarRing),
            Action::TiePost { end, post } => {
                return Some(if post == self.ring_post {
                    self.tie_fixture(end, Tie::NearRing);
                    happening(Cue::KnotCaught, me, Some(here), Some(end), Some(post), 0)
                } else {
                    happening(Cue::KnotSlipped, me, Some(here), Some(end), Some(post), 0)
                });
            }
            Action::TieWheel { end } => {
                self.tie_fixture(end, Tie::Wheel);
                return self.settle(None);
            }
            Action::Untie { end } => {
                let at = self.ends[end as usize].at;
                let tie = self.ends[end as usize].tie.take();
                if let Some(load) = tied_load(tie) {
                    self.loads[slot(load)] = Some(at);
                }
                return self.settle(None);
            }
            Action::TakeDown => {
                self.over = false;
                self.up = None;
                for e in &mut self.ends {
                    e.at = here;
                    e.holders = [false; 2];
                    e.holders[i] = true;
                }
            }
            Action::SlideDown => {
                self.players[i].at = lay.beam.as_ref().map_or(here, |b| b.bottom);
            }
            Action::Cross => {
                self.players[i].at = lay.across(here).unwrap_or(here);
            }
            Action::Climb => return Some(happening(Cue::LadderSnapped, me, Some(here), None, None, 0)),
            Action::Jump => return Some(happening(Cue::Balked, me, Some(here), None, None, 0)),
            Action::GoOn => {
                self.enter(self.chamber + 1);
                return Some(happening(Cue::ClimbedOn, None, None, None, None, 0));
            }
            Action::Restart => {
                self.restarts += 1;
                self.enter(self.chamber);
                return Some(happening(Cue::Restarted, me, None, None, None, 0));
            }
        }
        None
    }

    /// Ties an end to a fixture; the knot takes the weight, so every grip on it is released.
    fn tie_fixture(&mut self, end: u8, tie: Tie) {
        let e = &mut self.ends[end as usize];
        e.tie = Some(tie);
        e.holders = [false; 2];
        for p in &mut self.players {
            if p.hanging == Some(end) {
                p.hanging = None;
            }
        }
    }

    /// Describes a walk that could not happen, with where it was heading.
    fn failed_walk(&self, cue: Cue, role: Role, end: u8, to: Place) -> Option<Happening> {
        let here = self.players[seat(role)].at;
        let mut h = happening(cue, Some(role), Some(here), Some(end), None, 0);
        h.to = Some(to);
        Some(h)
    }

    /// Moves a standing player, dragging the ends they hold if the rope allows it.
    ///
    /// A walk the rope cannot follow is accepted but leaves everything in
    /// place and returns an outcome at the walker's place naming the destination.
    fn walk(&mut self, role: Role, to: Place) -> Option<Happening> {
        let i = seat(role);
        let mine = self.held(role);
        if let Some(&e) = mine.iter().find(|&&e| tied_load(self.ends[e as usize].tie).is_some()) {
            return self.failed_walk(Cue::TooHeavy, role, e, to);
        }
        if let Some(&e) = mine.iter().find(|&&e| self.ends[e as usize].holders[1 - i]) {
            return self.failed_walk(Cue::Tugged, role, e, to);
        }
        let mut carried = mine.clone();
        if !self.over && mine.len() == 1 && self.free(1 - mine[0]) {
            carried.push(1 - mine[0]);
        }
        let mut at = [self.ends[0].at, self.ends[1].at];
        for &e in &carried {
            at[e as usize] = to;
        }
        if !carried.is_empty() && self.rope_needed(at) > ROPE {
            return self.failed_walk(Cue::RopeShort, role, carried[0], to);
        }
        self.players[i].at = to;
        for &e in &carried {
            self.ends[e as usize].at = to;
            self.ends[e as usize].holders[i] = true;
        }
        None
    }

    /// Resolves the rope over the beam after a change in weight or grip.
    ///
    /// `haul` adds the hauler's weight to the end they pull without letting
    /// their own standing grip pin it for this resolution. Movement is visible
    /// as changed positions; resistance that leaves positions unchanged
    /// (taut rope, an inch of lift, a creaking wheel) is returned as an outcome.
    fn settle(&mut self, haul: Option<(u8, Role)>) -> Option<Happening> {
        let beam = self.lay().beam.as_ref().filter(|_| self.over)?;
        let hauler = haul.map(|(_, r)| r);
        let pull = |s: &Self, e: u8| {
            s.weight(e) + if haul.map(|h| h.0) == Some(e) { PLAYER } else { 0 }
        };
        let w = [pull(self, 0), pull(self, 1)];

        if let Some(k) = (0..2u8).find(|&e| self.ends[e as usize].tie == Some(Tie::Wheel)) {
            let force = w[1 - k as usize];
            if force > BELL {
                self.rung = true;
                return Some(happening(Cue::Rang, None, None, None, None, 100));
            }
            if force > 0 {
                let turn = (force as u16 * 100 / BELL as u16) as u8;
                return Some(happening(Cue::Creaked, hauler, self.lay().wheel, Some(k), None, turn));
            }
            return None;
        }

        if self.pinned(0, hauler) || self.pinned(1, hauler) {
            return haul.map(|(e, r)| happening(Cue::HeldFast, Some(r), Some(beam.bottom), Some(e), None, 0));
        }
        let heavy = if w[0] > w[1] { 0u8 } else { 1u8 };
        let light = 1 - heavy;
        if w[0] == w[1] || self.up == Some(light) {
            if w[0] > 0 && w[1] > 0 {
                let cue = if haul.is_some() && w[0] == w[1] { Cue::Inched } else { Cue::Taut };
                let end = haul.map_or(light, |h| 1 - h.0);
                return Some(happening(cue, hauler, Some(beam.bottom), Some(end), None, 0));
            }
            return None;
        }
        if w[light as usize] == 0 {
            self.over = false;
            self.up = None;
            for e in &mut self.ends {
                e.at = beam.bottom;
                e.holders = [false; 2];
            }
            for p in &mut self.players {
                if p.hanging.is_some() {
                    p.hanging = None;
                    p.at = beam.bottom;
                }
            }
            return Some(happening(Cue::RanOff, None, Some(beam.bottom), Some(light), None, 0));
        }
        self.up = Some(light);
        self.ends[light as usize].at = beam.top;
        self.ends[heavy as usize].at = beam.bottom;
        for (end, place) in [(light, beam.top), (heavy, beam.bottom)] {
            for p in &mut self.players {
                if p.hanging == Some(end) {
                    p.at = place;
                }
            }
        }
        None
    }

    /// Projects what `role` perceives from their position.
    ///
    /// Positions, grips and ties appear only where the viewer can see them.
    /// The view is a function of the state alone: transient outcomes belong to
    /// observations, not to the view.
    pub fn view(&self, role: Role) -> View {
        let i = seat(role);
        let me = &self.players[i];
        let them = &self.players[1 - i];
        let lay = self.lay();
        let sees = |p: Place| lay.sight(me.at, p);
        let partner = (sees(them.at) >= Sight::Glimpse).then(|| PartnerView {
            place: them.at,
            hanging: them.hanging,
            holding: self.held(partner_of(role)),
        });
        let ends: Vec<EndView> = (0..2u8)
            .filter(|&e| sees(self.ends[e as usize].at) >= Sight::Glimpse)
            .map(|e| {
                let end = &self.ends[e as usize];
                EndView {
                    end: e,
                    place: end.at,
                    tie: end.tie,
                    held_by_you: end.holders[i],
                    held_by_partner: end.holders[1 - i],
                }
            })
            .collect();
        let mut loads = Vec::new();
        for load in [Load::Sandbag, Load::Crate] {
            if let Some(place) = self.loads[slot(load)].filter(|p| sees(*p) == Sight::Full) {
                loads.push(LoadView { load, place, tied_to: None });
            }
        }
        for end in &ends {
            if let Some(load) = tied_load(end.tie) {
                loads.push(LoadView { load, place: end.place, tied_to: Some(end.end) });
            }
        }
        let mut posts = Vec::new();
        if let Some(rail) = lay.railing.filter(|r| sees(*r) == Sight::Full) {
            let from_across = me.at != rail;
            posts = self
                .posts
                .iter()
                .enumerate()
                .map(|(p, f)| PostView {
                    index: p as u8,
                    feature: FEATURES[*f as usize],
                    ring: from_across && p as u8 == self.ring_post,
                })
                .collect();
            if from_across {
                posts.reverse();
            }
        }
        let in_sight = |level: Sight| lay.places.iter().copied().filter(|p| sees(*p) == level).collect();
        View {
            chamber: self.chamber,
            place: me.at,
            visible: in_sight(Sight::Full),
            glimpsed: in_sight(Sight::Glimpse),
            hanging: me.hanging,
            holding: self.held(role),
            partner,
            rope: RopeView { over_beam: self.over, up: self.up, ends },
            loads,
            posts,
            plaque: lay.wheel == Some(me.at),
            actions: self.options(role),
            rung: self.rung,
        }
    }

    /// The seeded post hiding the near ring, for tests.
    #[cfg(test)]
    pub fn ring_post(&self) -> u8 {
        self.ring_post
    }

    /// The shared result once the bell has rung.
    pub fn completion(&self) -> Option<Completion> {
        self.rung.then_some(Completion { rung: true, moves: self.moves, restarts: self.restarts })
    }
}
