//! The bell-ringer: a scripted partner that can take either seat.
//!
//! The policy reads only its own role view, the observations the game gives
//! it and the partner's chat messages. It never sees an action, so it infers
//! who climbs from how the view changes. Each decision re-plans from the current
//! view instead of following a fixed script, so the partner recovers from
//! the other player's detours and wrong tries the same way a person would:
//! it works out which step the chamber needs next, takes it if that step is
//! its own, and otherwise asks for it once in plain words.
//!
//! Every chamber is solved by the same hoist: one player (the *anchor*)
//! holds an end with the sandbag tied to it, the other (the *climber*) hangs
//! on the opposite end, and when the anchor hangs on as well, the heavier
//! side lifts the climber to the top of the beam. Who climbs is negotiated:
//! the partner proposes a split when it enters a chamber, and it adopts the
//! other player's preference when they state one in chat ("I'll go up",
//! "you go up") or act it out (hanging on a bare end, tying the sandbag on).
//! After the hoist, the chamber-specific steps follow: the crate in the loft,
//! the span across the gallery, and the wheel of the bell.
//!
//! The partner shares what only it can see. On the far gallery it reads the
//! hidden ring off the railing and gives the post's carving and position in
//! the other player's left-to-right order. At the railing it parses such a
//! description, tries the best-matching post, and moves on to the next
//! candidate when a knot slips.

use crate::chambers::{layout, name, Layout};
use crate::{Action, Completion, Cue, Feature, Load, Observation, PartnerView, Place, PostView, Tie, View, Who};
use parlando_game_sdk::agent::{
    Agent, Definition, Delivery, InitContext, RespondReason, Response, Result, WakeupRequest,
};
use parlando_game_sdk::Role;
use serde::Deserialize;
use std::time::Duration;

/// Delay before each own action in live play, so the browser can finish animating the last change.
const LIVE_PAUSE: Duration = Duration::from_millis(1400);
/// Accepted actions that must pass after a restart before the partner restarts again.
const RESTART_GRACE: u32 = 4;

/// Whether the partner waits for the scene to animate before acting.
#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PartnerPacing {
    /// Pause before each own action for a participant watching the scene.
    #[default]
    Live,
    /// Act at every decision opportunity, for headless experiments.
    Instant,
}

/// Dashboard settings of one partner instance.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PartnerConfig {
    pacing: PartnerPacing,
}

/// One of the two players, from the partner's point of view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seat {
    /// The partner policy itself.
    Me,
    /// The other player.
    Them,
}

impl Seat {
    /// The other player.
    fn other(self) -> Seat {
        match self {
            Seat::Me => Seat::Them,
            Seat::Them => Seat::Me,
        }
    }
}

/// The next step the chamber needs, as seen by the partner.
#[derive(Clone, Debug, PartialEq)]
enum Plan {
    /// The partner takes this listed action.
    Act(Action),
    /// The other player should act; the text asks them to.
    Ask(String),
    /// Nothing to do until something changes.
    Wait,
    /// The chamber cannot be finished from here; it should be restarted.
    Stuck,
}

/// A side of the railing as the speaker or listener faces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// Whose left and right a description uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Frame {
    /// The speaker's own left and right ("my left", or unqualified).
    Speaker,
    /// The listener's left and right ("your left").
    Listener,
}

/// What the other player has said about the post with the hidden ring.
#[derive(Clone, Debug, Default, PartialEq)]
struct Hint {
    feature: Option<Feature>,
    /// A side and a count from that side; a count of zero means "the outermost matching post".
    position: Option<(Side, u8)>,
    frame: Option<Frame>,
}

impl Hint {
    /// Combines a new description with an earlier one; fields the new one names replace the old.
    fn merge(self, newer: Hint) -> Hint {
        Hint {
            feature: newer.feature.or(self.feature),
            position: newer.position.or(self.position),
            frame: if newer.position.is_some() { newer.frame } else { self.frame },
        }
    }

    /// Reads a carving and a position from free text, or `None` if the text names neither.
    fn parse(lower: &str) -> Option<Hint> {
        let words: Vec<&str> = lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .collect();
        let has = |w: &str| words.contains(&w);
        let feature = if has("gull") || has("gulls") || has("bird") || has("seagull") {
            Some(Feature::CarvedGull)
        } else if has("hook") || has("hooks") || has("lantern") {
            Some(Feature::LanternHook)
        } else if has("band") || has("bands") || has("strap") {
            Some(Feature::IronBand)
        } else {
            None
        };
        let count = words.iter().find_map(|w| match *w {
            "first" | "1st" => Some(1),
            "second" | "2nd" => Some(2),
            "third" | "3rd" => Some(3),
            "fourth" | "4th" => Some(4),
            "fifth" | "5th" => Some(5),
            _ => None,
        });
        // "All right" is not a direction: a bare side word counts only next to railing words.
        let about_posts = feature.is_some()
            || count.is_some()
            || ["post", "posts", "from", "one", "end", "leftmost", "rightmost"].iter().any(|w| has(w));
        let side = if !about_posts {
            None
        } else if has("leftmost") || has("left") {
            Some(Side::Left)
        } else if has("rightmost") || has("right") {
            Some(Side::Right)
        } else {
            None
        };
        let position = if has("middle") || has("centre") || has("center") {
            Some((Side::Left, 3))
        } else {
            match (side, count) {
                (Some(s), Some(n)) => Some((s, n)),
                (None, Some(n)) => Some((Side::Left, n)),
                (Some(s), None) if has("leftmost") || has("rightmost") => Some((s, 1)),
                (Some(s), None) => Some((s, 0)),
                (None, None) => None,
            }
        };
        let frame = if lower.contains("your left") || lower.contains("your right") {
            Some(Frame::Listener)
        } else if lower.contains("my left") || lower.contains("my right") {
            Some(Frame::Speaker)
        } else {
            None
        };
        (feature.is_some() || position.is_some()).then_some(Hint { feature, position, frame })
    }
}

/// Colour word of a rope end, as tagged in the scene.
fn end_word(end: u8) -> &'static str {
    if end == 0 {
        "red"
    } else {
        "white"
    }
}

/// Spoken name of a post carving.
fn feature_word(feature: Feature) -> &'static str {
    match feature {
        Feature::LanternHook => "lantern hook",
        Feature::CarvedGull => "carved gull",
        Feature::IronBand => "iron band",
    }
}

/// Ordinal word for a position counted from 1.
fn ordinal(n: u8) -> &'static str {
    match n {
        1 => "first",
        2 => "second",
        3 => "third",
        4 => "fourth",
        _ => "fifth",
    }
}

/// Who should climb, if the text states a preference unambiguously.
fn climber_request(lower: &str) -> Option<Seat> {
    const THEY_CLIMB: &[&str] = &[
        "i'll go up", "i will go up", "i go up", "i'll climb", "i will climb", "let me go up",
        "let me climb", "pull me up", "lift me", "hoist me", "i'll be lifted", "i'll go first",
    ];
    const I_CLIMB: &[&str] = &[
        "you go up", "you climb", "you should go up", "you go first", "i'll pull you",
        "i will pull you", "i'll lift you", "i'll hoist you", "i'll be the counterweight",
        "i'll be counterweight", "i'll hold the sandbag", "i'll take the sandbag",
    ];
    let they = THEY_CLIMB.iter().any(|p| lower.contains(p));
    let me = I_CLIMB.iter().any(|p| lower.contains(p));
    match (they, me) {
        (true, false) => Some(Seat::Them),
        (false, true) => Some(Seat::Me),
        _ => None,
    }
}

/// The partner's view of one decision: its role view plus the chamber's layout.
struct Look<'a> {
    v: &'a View,
    lay: &'static Layout,
}

impl<'a> Look<'a> {
    /// Wraps a view with the layout of its chamber.
    fn new(v: &'a View) -> Self {
        Self { v, lay: layout(v.chamber) }
    }

    /// The other player, when in sight.
    fn them(&self) -> Option<&PartnerView> {
        self.v.partner.as_ref()
    }

    /// Where a player stands.
    fn at(&self, s: Seat) -> Option<Place> {
        match s {
            Seat::Me => Some(self.v.place),
            Seat::Them => self.them().map(|p| p.place),
        }
    }

    /// The end a player hangs on.
    fn hangs(&self, s: Seat) -> Option<u8> {
        match s {
            Seat::Me => self.v.hanging,
            Seat::Them => self.them().and_then(|p| p.hanging),
        }
    }

    /// Whether a player grips `end`, standing or hanging.
    fn holds(&self, s: Seat, end: u8) -> bool {
        match s {
            Seat::Me => self.v.holding.contains(&end),
            Seat::Them => self.them().is_some_and(|p| p.holding.contains(&end)),
        }
    }

    /// Whether a player grips or hangs on anything.
    fn busy(&self, s: Seat) -> bool {
        self.hangs(s).is_some() || (0..2).any(|e| self.holds(s, e))
    }

    /// Where an end lies, if visible.
    fn end_at(&self, end: u8) -> Option<Place> {
        self.v.rope.ends.iter().find(|e| e.end == end).map(|e| e.place)
    }

    /// What an end is tied to, if visible.
    fn tie(&self, end: u8) -> Option<Tie> {
        self.v.rope.ends.iter().find(|e| e.end == end).and_then(|e| e.tie)
    }

    /// The end tied to `tie`, if any is visible.
    fn tied_with(&self, tie: Tie) -> Option<u8> {
        self.v.rope.ends.iter().find(|e| e.tie == Some(tie)).map(|e| e.end)
    }

    /// Whether `load` lies loose where the partner stands.
    fn load_here(&self, load: Load) -> bool {
        self.v.loads.iter().any(|l| l.load == load && l.place == self.v.place && l.tied_to.is_none())
    }

    /// Whether the game lists `action` for the partner now.
    fn can(&self, action: Action) -> bool {
        self.v.actions.iter().any(|c| c.action == action)
    }

    /// The beam's lower and upper places.
    fn beam(&self) -> (Place, Place) {
        let beam = self.lay.beam.as_ref().expect("every chamber has a beam");
        (beam.bottom, beam.top)
    }

    /// The player standing at the top of the beam, if exactly one does.
    fn lone_at_top(&self) -> Option<Seat> {
        let (_, top) = self.beam();
        match (self.at(Seat::Me) == Some(top), self.at(Seat::Them) == Some(top)) {
            (true, false) => Some(Seat::Me),
            (false, true) => Some(Seat::Them),
            _ => None,
        }
    }
}

/// Takes `action` if the game lists it; otherwise waits for the view to change.
fn act(l: &Look, action: Action) -> Plan {
    if l.can(action) {
        Plan::Act(action)
    } else {
        Plan::Wait
    }
}

/// Walks one leg towards `target`, carrying any ends held; a hanging partner stands first.
fn walk_toward(l: &Look, target: Place) -> Plan {
    if l.hangs(Seat::Me).is_some() {
        return act(l, Action::Stand);
    }
    let here = l.lay.distance(l.v.place, target);
    l.v.actions
        .iter()
        .filter_map(|c| match c.action {
            Action::Walk { to } => Some((l.lay.distance(to, target), c.action)),
            _ => None,
        })
        .filter(|(d, _)| *d < here)
        .min_by_key(|(d, _)| *d)
        .map_or(Plan::Stuck, |(_, a)| Plan::Act(a))
}

/// Per-session memory of the partner policy.
pub struct Partner {
    role: Role,
    pause: Duration,
    view: Option<View>,
    /// Who climbs in the current chamber.
    climber: Seat,
    /// Messages to send with the next response.
    outbox: Vec<String>,
    /// The last request made of the other player, so it is not repeated.
    last_ask: Option<String>,
    /// The latest description of the ring post received in chat.
    hint: Option<Hint>,
    /// Posts the partner has tied to without finding the ring.
    tried: Vec<u8>,
    /// Transitions perceived since the partner last restarted a chamber.
    since_restart: u32,
    /// Whether an action was accepted since the last pause, so the next own action should wait.
    settle: bool,
    /// Whether a wakeup is pending.
    waiting: bool,
}

impl Partner {
    /// Creates the policy for one seat; `pause` is the live delay before own actions.
    fn new(role: Role, pause: Duration) -> Self {
        Self {
            role,
            pause,
            view: None,
            climber: Seat::Them,
            outbox: Vec::new(),
            last_ask: None,
            hint: None,
            tried: Vec::new(),
            since_restart: RESTART_GRACE,
            settle: false,
            waiting: false,
        }
    }

    /// The split the partner proposes on entering a chamber.
    ///
    /// Seat A climbs in the traverse and anchors the other hoists; seat B
    /// does the opposite. Two partners paired with each other therefore agree
    /// without negotiating, and a human meets both roles over the climb.
    fn proposed_climber(&self, chamber: u8) -> Seat {
        let a_climbs = chamber == 2;
        if a_climbs == (self.role == Role::A) {
            Seat::Me
        } else {
            Seat::Them
        }
    }

    /// The greeting and proposal for a chamber.
    fn proposal(chamber: u8, climber: Seat) -> String {
        match (chamber, climber) {
            (1, Seat::Them) => "The ladder is broken, but we can make a hoist over the hatch beam. I'll be the counterweight with the sandbag, and you go up.".into(),
            (1, Seat::Me) => "The ladder is broken, but we can make a hoist over the hatch beam. You be the counterweight with the sandbag, and I'll go up.".into(),
            (2, Seat::Me) => "There's a beam under the far gallery. Pull me up there with the sandbag, and I'll get the rope across the gap to you.".into(),
            (2, Seat::Them) => "There's a beam under the far gallery. I'll be the counterweight again, and you go up. Then you can get the rope across the gap to me.".into(),
            (_, Seat::Them) => "That's the bell up there. Same hoist again: I'll be the counterweight, and you go up to the wheel.".into(),
            (_, Seat::Me) => "That's the bell up there. Same hoist again: you be the counterweight, and I'll go up to the wheel.".into(),
        }
    }

    /// Acknowledges a change of who climbs.
    fn agree(climber: Seat) -> String {
        match climber {
            Seat::Them => "All right, you go up, and I'll be the counterweight.".into(),
            Seat::Me => "All right, I'll go up, and you be the counterweight.".into(),
        }
    }

    /// Stores a new view, resetting chamber memory when the chamber changes.
    fn update(&mut self, view: View) {
        let entered = self.view.as_ref().is_none_or(|old| old.chamber != view.chamber);
        if entered && !view.rung {
            self.climber = self.proposed_climber(view.chamber);
            self.hint = None;
            self.tried.clear();
            self.last_ask = None;
            self.outbox.push(Self::proposal(view.chamber, self.climber));
            // Give the other player time to read the proposal before the first move.
            self.settle = true;
        }
        self.view = Some(view);
        // Whoever reached the top is the climber for the rest of the chamber.
        if let Some(c) = self.view.as_ref().and_then(|v| Look::new(v).lone_at_top()) {
            self.climber = c;
        }
    }

    /// Comments on a perceived trace-less outcome and records failed posts.
    fn react_to(&mut self, c: &Observation) {
        let Some(v) = &self.view else { return };
        let directions = post_directions(v);
        let mine = c.who == Some(Who::You);
        let note = match c.cue {
            Cue::KnotSlipped if mine => {
                if let Some(p) = c.post {
                    self.tried.push(p);
                }
                Some("That knot slipped off, so there's no ring behind that post.".to_string())
            }
            Cue::KnotSlipped => directions.as_ref().map(|d| format!("Not that one. {d}")),
            Cue::RanOff => Some("The rope ran off the beam: nothing was weighing down the other side.".into()),
            Cue::Inched if !mine => Some("Hauling alone only lifts it an inch. We need more weight on one side.".into()),
            Cue::RopeShort if !mine => Some("The rope doesn't reach that far.".into()),
            Cue::LadderSnapped if !mine => Some("That ladder won't hold us. Let's use the beam.".into()),
            Cue::Balked if !mine => Some("It's too far to jump. We'll need the rope.".into()),
            _ => None,
        };
        self.outbox.extend(note);
    }

    /// Infers who climbs from how the other player's visible state changed before the hoist is done.
    ///
    /// `old` is the view before a transition that was not the partner policy's
    /// own action. The other player hanging on an end is a climber's move
    /// unless the end carries the sandbag, which makes them the counterweight.
    /// The other player tying the sandbag on also makes them the counterweight.
    fn infer_role(&mut self, old: Option<&View>) {
        let (Some(old), Some(v)) = (old, &self.view) else { return };
        let l = Look::new(v);
        if l.lone_at_top().is_some() || l.at(Seat::Me) == Some(l.beam().1) {
            return;
        }
        let hung_on = |view: &View| view.partner.as_ref().and_then(|p| p.hanging);
        let sandbag_tied = |view: &View| view.loads.iter().any(|x| x.load == Load::Sandbag && x.tied_to.is_some());
        let inferred = match hung_on(v) {
            Some(end) if hung_on(old) != Some(end) && l.tie(end) == Some(Tie::Sandbag) => Some(Seat::Me),
            Some(end) if hung_on(old) != Some(end) => Some(Seat::Them),
            _ if sandbag_tied(v) && !sandbag_tied(old) => Some(Seat::Me),
            _ => None,
        };
        if let Some(c) = inferred.filter(|c| *c != self.climber) {
            self.climber = c;
            self.last_ask = None;
            self.outbox.push(Self::agree(c));
        }
    }

    /// Registers a perceived transition: the game's observation, if any, and the resulting view.
    ///
    /// `own_action` is true exactly when the transition accepts this policy's own action.
    fn observe_transition(&mut self, observation: Option<Observation>, view: View, own_action: bool) {
        self.since_restart = self.since_restart.saturating_add(1);
        if observation.as_ref().is_some_and(|o| o.cue == Cue::Restarted && o.who == Some(Who::You)) {
            self.since_restart = 0;
        }
        self.settle = true;
        let old = self.view.clone();
        self.update(view);
        if let Some(o) = &observation {
            self.react_to(o);
        }
        if !own_action {
            self.infer_role(old.as_ref());
        }
    }

    /// Reads a chat message from the other player: a role preference, a post description, or a question.
    fn observe_message(&mut self, sender: Role, text: &str) {
        if sender == self.role {
            return;
        }
        let Some(v) = &self.view else { return };
        let lower = text.to_lowercase().replace('’', "'");
        let l = Look::new(v);
        let before_hoist = l.lone_at_top().is_none() && v.place != l.beam().1;
        if before_hoist {
            if let Some(c) = climber_request(&lower).filter(|c| *c != self.climber) {
                self.climber = c;
                self.last_ask = None;
                self.outbox.push(Self::agree(c));
                return;
            }
        }
        // Only the player across the gap can describe the ring post, and the partner listens
        // for a description only while it cannot see the ring itself.
        if v.chamber == 2 && post_directions(v).is_none() {
            if let Some(h) = Hint::parse(&lower) {
                self.hint = Some(match self.hint.take() {
                    Some(old) => old.merge(h),
                    None => h,
                });
                self.last_ask = None;
                return;
            }
        }
        if let Some(answer) = self.answer(&lower) {
            self.outbox.push(answer);
        }
    }

    /// Answers a question with what the partner can see or is waiting for.
    fn answer(&self, lower: &str) -> Option<String> {
        let v = self.view.as_ref()?;
        let asks = lower.contains('?')
            || ["help", "what now", "what should", "what do", "stuck", "how"].iter().any(|w| lower.contains(w));
        if !asks {
            return None;
        }
        if ["post", "ring", "which"].iter().any(|w| lower.contains(w)) {
            if let Some(d) = post_directions(v) {
                return Some(d);
            }
        }
        if v.plaque && ["plaque", "heavy", "weigh", "bell"].iter().any(|w| lower.contains(w)) {
            return Some("The plaque shows the bell outweighs one of us with the sandbag, so we both have to hang on.".into());
        }
        if lower.contains("where are you") {
            return Some(format!("I'm on {}.", name(v.place)));
        }
        Some(match self.plan() {
            Plan::Ask(text) => text,
            Plan::Act(_) => "Give me a moment, I'm doing the next bit.".into(),
            Plan::Wait | Plan::Stuck => "I'm not sure. Shall we try something else?".into(),
        })
    }

    /// Works out the next step from the current view.
    fn plan(&self) -> Plan {
        let Some(v) = &self.view else { return Plan::Wait };
        if v.rung {
            return Plan::Wait;
        }
        let l = Look::new(v);
        if l.can(Action::GoOn) {
            return Plan::Act(Action::GoOn);
        }
        let (_, top) = l.beam();
        let climber = l.lone_at_top().unwrap_or(self.climber);
        let anyone_up = l.at(Seat::Me) == Some(top) || l.at(Seat::Them) == Some(top);
        // Once the wheel is tied, the climber has done their part at the top and slides back down.
        let wheel_tied = l.tied_with(Tie::Wheel).is_some();
        if !anyone_up && !wheel_tied {
            return self.hoist(&l, climber);
        }
        let plan = match v.chamber {
            1 => self.loft(&l, climber),
            2 => self.span(&l, climber),
            _ => self.bell(&l, climber),
        };
        if both_at_top(&l) && plan == Plan::Stuck {
            return release(&l, "Let go of the rope, and let's go on.");
        }
        plan
    }

    /// Lifts the climber to the top of the beam with the anchor and the sandbag as counterweight.
    fn hoist(&self, l: &Look, climber: Seat) -> Plan {
        let (bottom, _) = l.beam();
        let anchor = climber.other();
        let v = l.v;
        if !v.rope.over_beam {
            return coil_to_beam(l, bottom);
        }
        if v.rope.up.is_some() {
            // Something other than a player went up: drop it by letting go.
            return if l.busy(Seat::Me) {
                act(l, Action::LetGo)
            } else if l.busy(Seat::Them) {
                Plan::Ask("Let go of the rope. The wrong side went up.".into())
            } else {
                Plan::Stuck
            };
        }
        let held_by = |s: Seat| (0..2u8).filter(|&e| l.holds(s, e)).collect::<Vec<_>>();
        let weight_end = l.tied_with(Tie::Sandbag).or_else(|| match held_by(anchor)[..] {
            [e] => Some(e),
            _ => None,
        });
        let Some(w) = weight_end else {
            return match anchor {
                Seat::Me if v.place != bottom => walk_toward(l, bottom),
                Seat::Me => {
                    let e = if l.holds(Seat::Them, 1) { 0 } else { 1 };
                    act(l, Action::Grab { end: e })
                }
                Seat::Them => Plan::Ask("Take hold of the white end and tie the sandbag to it. Then I'll hang on the red end, and you can pull me up.".into()),
            };
        };
        let lift = 1 - w;
        let (wn, ln) = (end_word(w), end_word(lift));
        if l.tie(w).is_some_and(|t| t != Tie::Sandbag) {
            return Plan::Stuck;
        }
        if l.tie(w) != Some(Tie::Sandbag) {
            return match anchor {
                Seat::Me if l.load_here(Load::Sandbag) => act(l, Action::TieLoad { end: w, load: Load::Sandbag }),
                Seat::Me => Plan::Stuck,
                Seat::Them => Plan::Ask(format!("Tie the sandbag to the {wn} end you're holding.")),
            };
        }
        if !l.holds(anchor, w) {
            return match anchor {
                Seat::Me if v.place != bottom => walk_toward(l, bottom),
                Seat::Me => act(l, Action::Grab { end: w }),
                Seat::Them => Plan::Ask(format!("Hold on to the {wn} end, the one with the sandbag.")),
            };
        }
        if l.hangs(climber) != Some(lift) {
            return match climber {
                Seat::Me if l.holds(Seat::Me, w) => act(l, Action::LetGo),
                Seat::Me if v.place != bottom => walk_toward(l, bottom),
                Seat::Me => act(l, Action::Hang { end: lift }),
                Seat::Them => Plan::Ask(format!("Hang on the {ln} end. With the sandbag I'm heavier than you, so you'll go up.")),
            };
        }
        if l.hangs(anchor) != Some(w) {
            return match anchor {
                Seat::Me => act(l, Action::Hang { end: w }),
                Seat::Them => Plan::Ask(format!("Now hang your weight on the {wn} end. You and the sandbag will pull me up.")),
            };
        }
        Plan::Stuck
    }

    /// Chamber 1 after the hoist: the crate in the loft lifts the anchor.
    fn loft(&self, l: &Look, climber: Seat) -> Plan {
        if both_at_top(l) {
            return release(l, "Let go of the rope, and let's climb on.");
        }
        let anchor = climber.other();
        let (Some(lift), true) = (l.v.rope.up, l.v.rope.over_beam) else { return Plan::Stuck };
        let w = 1 - lift;
        let (wn, ln) = (end_word(w), end_word(lift));
        if l.tie(lift) != Some(Tie::Crate) {
            return match climber {
                Seat::Me if l.hangs(Seat::Me).is_some() => act(l, Action::Stand),
                Seat::Me if l.load_here(Load::Crate) => act(l, Action::TieLoad { end: lift, load: Load::Crate }),
                Seat::Me => Plan::Stuck,
                Seat::Them => Plan::Ask(format!("Put your feet down up there. If there's anything heavy in the loft, tie it to the {ln} end. It can pull me up.")),
            };
        }
        if l.hangs(anchor) != Some(w) {
            return match anchor {
                Seat::Me => act(l, Action::Hang { end: w }),
                Seat::Them => Plan::Ask(format!("Hang on the {wn} end again.")),
            };
        }
        if l.busy(climber) {
            return match climber {
                Seat::Me => act(l, Action::LetGo),
                Seat::Them => Plan::Ask("Now let go of the rope.".into()),
            };
        }
        if l.tie(w) == Some(Tie::Sandbag) {
            return match anchor {
                Seat::Me => act(l, Action::Untie { end: w }),
                Seat::Them => Plan::Ask(format!("Untie the sandbag from the {wn} end. The crate will pull you up.")),
            };
        }
        Plan::Stuck
    }

    /// Chamber 2 after the hoist: take the rope up, span the gap, and cross.
    fn span(&self, l: &Look, climber: Seat) -> Plan {
        if both_at_top(l) {
            return release(l, "Let go of the rope, and let's go through the door.");
        }
        let (bottom, top) = l.beam();
        let anchor = climber.other();
        let v = l.v;
        let near = Place::NearGallery;
        let goto = |s: Seat, to: Place, ask: &str| match s {
            Seat::Me => walk_toward(l, to),
            Seat::Them => Plan::Ask(ask.into()),
        };
        let spanned = l.tied_with(Tie::FarRing).is_some() && l.tied_with(Tie::NearRing).is_some();
        if spanned {
            if l.at(anchor) != Some(near) {
                return goto(anchor, near, "Go up the stairs to the near gallery.");
            }
            return match anchor {
                Seat::Me if l.busy(Seat::Me) => act(l, Action::LetGo),
                Seat::Me => act(l, Action::Cross),
                Seat::Them => Plan::Ask("The rope is tied on both sides. Cross the gap hand over hand.".into()),
            };
        }
        if v.rope.over_beam {
            let Some(lift) = v.rope.up else { return Plan::Stuck };
            let w = 1 - lift;
            if l.hangs(climber).is_some() {
                return match climber {
                    Seat::Me => act(l, Action::Stand),
                    Seat::Them => Plan::Ask("Put your feet down on the gallery, but keep hold of the rope.".into()),
                };
            }
            if l.tie(w).is_some() || l.holds(anchor, w) {
                return match anchor {
                    Seat::Me if l.tie(w).is_some() && v.place != bottom => walk_toward(l, bottom),
                    Seat::Me if l.tie(w).is_some() => act(l, Action::Untie { end: w }),
                    Seat::Me => act(l, Action::LetGo),
                    Seat::Them => Plan::Ask("Untie the sandbag and let go of the rope, so I can pull it up.".into()),
                };
            }
            return match climber {
                Seat::Me if !l.holds(Seat::Me, lift) => act(l, Action::Grab { end: lift }),
                Seat::Me => act(l, Action::TakeDown),
                Seat::Them => Plan::Ask("Now pull the rope up off the beam, so we can get it across the gap.".into()),
            };
        }
        let Some(ring_end) = l.tied_with(Tie::FarRing) else {
            let Some(e) = (0..2u8).find(|&e| l.end_at(e) == Some(top) && l.tie(e).is_none()) else {
                return Plan::Stuck;
            };
            return match climber {
                Seat::Me => act(l, Action::TieRing { end: e }),
                Seat::Them => Plan::Ask("Tie one end of the rope to the iron ring beside you.".into()),
            };
        };
        let other = 1 - ring_end;
        let on = end_word(other);
        match l.end_at(other) {
            Some(p) if p == top => {
                if l.at(anchor) != Some(near) {
                    return goto(anchor, near, "Go up the stairs to the near gallery, across the gap from me, and I'll throw you the rope.");
                }
                match climber {
                    Seat::Me if !l.holds(Seat::Me, other) => act(l, Action::Grab { end: other }),
                    Seat::Me => act(l, Action::ThrowTo { end: other }),
                    Seat::Them => Plan::Ask(format!("Throw the {on} end across the gap to me.")),
                }
            }
            Some(p) if p == near && l.tie(other).is_none() => match anchor {
                Seat::Me => match self.choose_post(v) {
                    Some(post) => act(l, Action::TiePost { end: other, post }),
                    None => Plan::Ask(self.post_question()),
                },
                Seat::Them => match post_directions(v) {
                    Some(d) => Plan::Ask(d),
                    None => Plan::Wait,
                },
            },
            _ => Plan::Stuck,
        }
    }

    /// Chamber 3 after the hoist: tie the wheel, then both players hang on the free end.
    fn bell(&self, l: &Look, climber: Seat) -> Plan {
        let (bottom, top) = l.beam();
        let anchor = climber.other();
        let v = l.v;
        if !v.rope.over_beam {
            return Plan::Stuck;
        }
        let Some(wheel_end) = l.tied_with(Tie::Wheel) else {
            let Some(lift) = v.rope.up else { return Plan::Stuck };
            let w = 1 - lift;
            if !l.holds(anchor, w) {
                return match anchor {
                    Seat::Me => act(l, Action::Hang { end: w }),
                    Seat::Them => Plan::Ask(format!("Keep hanging on the {} end.", end_word(w))),
                };
            }
            return match climber {
                Seat::Me if l.hangs(Seat::Me).is_some() => act(l, Action::Stand),
                Seat::Me => act(l, Action::TieWheel { end: lift }),
                Seat::Them => Plan::Ask("Put your feet down on the frame and tie your end to the ring on the wheel's rim.".into()),
            };
        };
        let free = 1 - wheel_end;
        let fw = end_word(free);
        for s in [climber, anchor] {
            if l.at(s) == Some(top) {
                return match s {
                    Seat::Me if l.busy(Seat::Me) => act(l, Action::LetGo),
                    Seat::Me => act(l, Action::SlideDown),
                    Seat::Them => Plan::Ask(format!("Now slide down the {fw} end to the ledge and hang on it with me. One of us with the sandbag only makes the wheel creak.")),
                };
            }
        }
        for s in [anchor, climber] {
            if l.at(s) == Some(bottom) && l.hangs(s) != Some(free) {
                return match s {
                    Seat::Me if l.hangs(Seat::Me).is_some() => act(l, Action::LetGo),
                    Seat::Me => act(l, Action::Hang { end: free }),
                    Seat::Them => Plan::Ask(format!("Hang on the {fw} end with me. Together we're heavy enough to swing the bell.")),
                };
            }
        }
        Plan::Stuck
    }

    /// The untried post that best matches the latest description, if it names anything usable.
    fn choose_post(&self, v: &View) -> Option<u8> {
        let hint = self.hint.as_ref()?;
        let untried: Vec<&PostView> = v.posts.iter().filter(|p| !self.tried.contains(&p.index)).collect();
        let matching: Vec<&PostView> = untried.iter().copied().filter(|p| Some(p.feature) == hint.feature).collect();
        let pool = if matching.is_empty() { untried } else { matching };
        let count = v.posts.len() as u8;
        // The partner stands at the railing, so its own left-to-right order is the index order;
        // the speaker across the gap sees the posts in reverse.
        let from = |index: u8, side: Side, frame: Frame| match (side, frame) {
            (Side::Left, Frame::Listener) | (Side::Right, Frame::Speaker) => index + 1,
            (Side::Right, Frame::Listener) | (Side::Left, Frame::Speaker) => count - index,
        };
        // The speaker's own frame outweighs the listener's, and a count over all posts
        // outweighs a count among the posts with the named carving.
        let frames: &[(Frame, u8)] = match hint.frame {
            Some(f) => &[(f, 4)][..],
            None => &[(Frame::Speaker, 4), (Frame::Listener, 1)][..],
        };
        let score = |p: &PostView| -> u8 {
            let Some((side, n)) = hint.position else { return 0 };
            frames
                .iter()
                .map(|(frame, weight)| {
                    let overall = from(p.index, side, *frame);
                    let rank = 1 + pool
                        .iter()
                        .filter(|q| from(q.index, side, *frame) < overall)
                        .count() as u8;
                    let fit = if n == 0 {
                        u8::from(rank == 1) * 2
                    } else if overall == n {
                        2
                    } else {
                        u8::from(hint.feature.is_some() && rank == n)
                    };
                    weight * fit
                })
                .sum()
        };
        if hint.feature.is_none() && hint.position.is_none() {
            return None;
        }
        pool.iter()
            .max_by_key(|p| (score(p), std::cmp::Reverse(p.index)))
            .filter(|p| hint.position.is_none() || score(p) > 0 || hint.feature.is_some())
            .map(|p| p.index)
    }

    /// Asks the far-side player which post hides the ring.
    fn post_question(&self) -> String {
        if self.tried.is_empty() {
            "I'm at the railing with the rope. Can you see which post has the ring on your side? Tell me what's carved on it (a lantern hook, a carved gull or an iron band) and where it is.".into()
        } else {
            "That didn't find the ring. Which post is it exactly? Tell me its carving and count from one end.".into()
        }
    }

    /// Restarts a chamber that cannot be finished, unless a restart happened very recently.
    fn unstick(&self, l: &Look) -> Option<Action> {
        (self.since_restart >= RESTART_GRACE && l.can(Action::Restart)).then_some(Action::Restart)
    }

    /// Explains an own action whose purpose the other player might not see.
    fn narrate(&self, l: &Look, action: Action) -> Option<String> {
        match action {
            Action::TieWheel { .. } => Some("There's a plaque up here: the bell outweighs one of us with the sandbag. I'm tying my end to the wheel, then we both hang on the other end.".into()),
            Action::TakeDown => Some("I've pulled the rope up.".into()),
            Action::Restart => Some("We're tangled up. I'll start this chamber over.".into()),
            Action::ThrowTo { .. } => Some("Catch!".into()),
            Action::TiePost { post, .. } => {
                let p = l.v.posts.iter().find(|p| p.index == post)?;
                Some(format!("Trying the {} post, the {} from my left.", feature_word(p.feature), ordinal(post + 1)))
            }
            _ => None,
        }
    }

    /// Chooses this decision's action and messages, pausing first in live play.
    fn respond(&mut self, reason: RespondReason) -> Response<Action> {
        if matches!(reason, RespondReason::WakeupDue) {
            self.waiting = false;
        }
        let plan = self.plan();
        let mut action = match &plan {
            Plan::Act(a) => Some(*a),
            Plan::Ask(text) => {
                if self.last_ask.as_deref() != Some(text) {
                    self.outbox.push(text.clone());
                    self.last_ask = Some(text.clone());
                }
                None
            }
            Plan::Wait => None,
            Plan::Stuck => self.view.as_ref().and_then(|v| self.unstick(&Look::new(v))),
        };
        if matches!(reason, RespondReason::ActionRejected(_)) {
            action = None;
        }
        let mut wakeup = None;
        if action.is_some() && !self.pause.is_zero() && (self.settle || self.waiting) {
            if self.settle {
                wakeup = Some(WakeupRequest::After(self.pause));
                self.settle = false;
                self.waiting = true;
            }
            action = None;
        }
        if let (Some(a), Some(v)) = (action, &self.view) {
            let note = self.narrate(&Look::new(v), a);
            self.outbox.extend(note);
        }
        // An answer and a fresh request can say the same thing; send each sentence once.
        let mut lines: Vec<String> = Vec::new();
        for line in std::mem::take(&mut self.outbox) {
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        let message = (!lines.is_empty()).then(|| lines.join(" "));
        Response { action, message, wakeup }
    }
}

/// Whether both players stand at the top of the beam.
fn both_at_top(l: &Look) -> bool {
    let (_, top) = l.beam();
    l.at(Seat::Me) == Some(top) && l.at(Seat::Them) == Some(top)
}

/// Lets go of the rope, or asks the other player to, before moving on.
fn release(l: &Look, ask: &str) -> Plan {
    if l.busy(Seat::Me) {
        act(l, Action::LetGo)
    } else if l.busy(Seat::Them) {
        Plan::Ask(ask.into())
    } else {
        Plan::Wait
    }
}

/// Gets the coiled rope over the beam at `bottom`.
fn coil_to_beam(l: &Look, bottom: Place) -> Plan {
    let v = l.v;
    let mine = (0..2u8).filter(|&e| l.holds(Seat::Me, e)).count();
    let theirs = (0..2u8).filter(|&e| l.holds(Seat::Them, e)).count();
    if mine == 2 {
        return if v.place == bottom { act(l, Action::ThrowOver) } else { walk_toward(l, bottom) };
    }
    if theirs == 2 {
        return if l.at(Seat::Them) == Some(bottom) {
            Plan::Ask("Throw the rope over the beam.".into())
        } else {
            Plan::Ask("Bring the rope under the beam and throw it over.".into())
        };
    }
    if mine == 1 {
        return act(l, Action::LetGo);
    }
    if theirs == 1 {
        return Plan::Ask("Let go of the rope, so I can coil it up.".into());
    }
    if let Some(e) = (0..2u8).find(|&e| l.end_at(e) == Some(v.place) && l.tie(e).is_some()) {
        return act(l, Action::Untie { end: e });
    }
    if l.can(Action::PickUp) {
        return Plan::Act(Action::PickUp);
    }
    match l.end_at(0).filter(|p| Some(*p) == l.end_at(1)) {
        Some(p) if l.lay.distance(v.place, p) < u8::MAX && p != v.place => walk_toward(l, p),
        _ => Plan::Stuck,
    }
}

/// Directions to the post hiding the ring, in the other player's left-to-right order.
///
/// Returns `None` unless the partner can see the ring, which only happens
/// from across the gap. The other player then stands at the railing, where
/// the posts run left to right in index order.
fn post_directions(v: &View) -> Option<String> {
    let ring = v.posts.iter().find(|p| p.ring)?;
    let feature = feature_word(ring.feature);
    let twins = v.posts.iter().filter(|p| p.feature == ring.feature).count();
    let place = ordinal(ring.index + 1);
    Some(if twins == 1 {
        format!("Tie your end round the post with the {feature}, the {place} from your left. The ring is on the side facing me.")
    } else {
        format!("Tie your end round the {place} post from your left. It has a {feature}, but not the other {feature} post. The ring is on the side facing me.")
    })
}

#[parlando_game_sdk::agent::async_trait]
impl Agent for Partner {
    type Config = PartnerConfig;
    type Action = Action;
    type View = View;
    type Observation = Observation;
    type Completion = Completion;

    /// Declares the policy identity and its one setting.
    fn definition() -> Definition {
        Definition {
            id: "bell_tower.partner",
            name: "Bell-tower partner",
            version: "1",
            description: "Climbs the tower with a human partner, proposing who climbs, sharing what it sees and asking for what it cannot do.",
            config_fields: r#"[{"key":"pacing","label":"Pacing","help":"Set instant pacing for headless experiments.","type":"choice","choices":[{"value":"live","label":"Live"},{"value":"instant","label":"Instant"}],"required":false,"default_value":"live"}]"#,
        }
    }

    /// Creates fresh memory for the assigned seat.
    async fn init(context: InitContext<PartnerConfig>) -> Result<Self> {
        let pause = match context.config.pacing {
            PartnerPacing::Live => LIVE_PAUSE,
            PartnerPacing::Instant => Duration::ZERO,
        };
        Ok(Self::new(context.role, pause))
    }

    /// Receives the opening view and queues the first proposal.
    async fn start(&mut self, view: View) -> Result<()> {
        self.update(view);
        Ok(())
    }

    /// Takes in the perceived transition first, then any chat message.
    async fn observe(&mut self, delivery: Delivery<Observation, View>) -> Result<()> {
        if let Some(t) = delivery.transition {
            self.observe_transition(t.observation, t.view, t.own_action);
        }
        if let Some(m) = delivery.message {
            self.observe_message(m.sender, &m.text);
        }
        Ok(())
    }

    /// Proposes at most one action and one message.
    async fn respond(&mut self, reason: RespondReason) -> Result<Response<Action>> {
        Ok(Partner::respond(self, reason))
    }
}

#[cfg(test)]
#[path = "partner_tests.rs"]
mod tests;
