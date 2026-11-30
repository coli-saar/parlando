//! The scripted, player-led Routing partner of Night Freight.
//!
//! The partner plays Routing against a human Freight player. It is not a language
//! model: every reply is a fixed template and every decision a deterministic rule,
//! so sessions are comparable across participants. It takes no initiative in the
//! planning. The human says what they need; the partner either puts it into its
//! notes or says why it cannot.
//!
//! Routing's notes are, per engine, a list of trips (a departure hour and the
//! next station). The partner writes them with `add_trip`, moves a departure with
//! `set_trip_depart` and clears with `truncate_trips`.
//!
//! What it does:
//!
//! * answers questions about Routing's private facts: trip times, how many cars an
//!   engine pulls, closed tracks, where the engines stand;
//! * carries out goals ("I need an engine at Dansville by 14:00", "bring E1 to
//!   Corning", "E1 can leave Corning at 07:00"): it chooses the engine that
//!   arrives first (ties by id), the shortest route, and the departure hours that
//!   closed tracks and trains already on a track force, and writes the trips;
//! * refuses, with the reason and the earliest alternative, when a goal cannot be
//!   met; a question ("can E1 be at Corning by 03:00?") is answered without
//!   changing the notes, and "yes" or "do it" then commits the last feasible answer;
//! * says "ready" or "wait" when told, replays and continues on its own, and
//!   explains a failed run on request.
//!
//! What it never does: propose a plan, volunteer facts, or speak unprompted other
//! than the opening line, a refusal, a clarifying question and a rejected edit.
//!
//! The partner reads only its own role view (briefing, map, notes, last run), so it
//! cannot know Freight's facts. Freight's cargo work and its durations are unknown
//! to it: it sets each new departure as early as the tracks allow, and the human
//! says when the cargo work is done ("E1 can leave Corning at 07:00"), which it
//! applies to the trip leaving there or remembers for the next one.
//!
//! Times are 24-hour clock hours, spoken or typed in any usual form (see
//! [`language`]). The partner always repeats times as `HH:00`, which doubles as its
//! confirmation of what it understood.

mod language;
mod railway;

use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

use parlando_game_sdk::agent::{Agent, Definition, Delivery, InitContext, RespondReason, Response, Result};
use serde::Deserialize;

use crate::notes::NoteEdit;
use crate::sim::EventKind;
use crate::{Action, Completion, LastRun, Phase, RoleNotes, Seat, View};
use language::{extract_engines, extract_stations, extract_time, normalize};
use railway::{apply_queued, best_way, clock, itineraries, Goal, Network, Trips, Way};

/// Delay before the next queued edit in live play.
const QUEUE_DELAY: Duration = Duration::from_millis(300);
/// The hour the day ends.
const HORIZON: u8 = 24;

const GREETING: &str = "I'm Routing. I know the trip times, the closed tracks and how many cars each engine pulls. Tell me where you need an engine and when, or ask me anything about the tracks.";
const HELP: &str = "You can ask how long a trip takes, how many cars an engine pulls, or which tracks are closed. You can tell me, for example, \"I need an engine at Dansville by 14:00\", \"E1 can leave Corning at 07:00\", or say \"ready\" when you are.";
const NOT_UNDERSTOOD: &str = "Sorry, I didn't catch that.";

/// Formats a duration, for example `1 hour` or `3 hours`.
fn hours(n: u32) -> String {
    format!("{n} hour{}", if n == 1 { "" } else { "s" })
}

/// Whether the normalized text contains any of the phrases as whole words.
fn has(text: &str, phrases: &[&str]) -> bool {
    let padded = format!(" {text} ");
    phrases.iter().any(|p| padded.contains(&format!(" {p} ")))
}

/// A feasible answer to a question, committed if the human says yes.
struct Pending {
    way: Way,
    goal: Goal,
}

/// One Routing seat: reads the human's words, answers, and edits its own notes.
pub struct Partner {
    /// The latest role view.
    view: Option<View>,
    /// Sentences to speak with the next response.
    outbox: Vec<String>,
    /// Edits and readiness changes still to send, one per decision.
    queue: VecDeque<Action>,
    /// The last feasible answer to a question.
    pending: Option<Pending>,
    /// For each committed goal: the engine and how many trips it had before.
    undo: Vec<(String, usize)>,
    /// Hours the human said an engine's cargo work at a station is done.
    cargo_ready: BTreeMap<(String, String), u8>,
    /// Whether the early-departure remark was made.
    assumed: bool,
    /// Utterances in a row that were not understood.
    failures: u32,
}

/// The partner has no settings.
#[derive(Deserialize)]
pub struct PartnerConfig {}

impl Partner {
    /// A partner with empty memory.
    fn new() -> Self {
        Self { view: None, outbox: vec![], queue: VecDeque::new(), pending: None, undo: vec![], cargo_ready: BTreeMap::new(), assumed: false, failures: 0 }
    }

    /// Stores the opening view and queues the greeting when seated as Routing.
    fn start(&mut self, view: View) {
        if view.role == Seat::Routing {
            self.say(GREETING);
        }
        self.view = Some(view);
    }

    /// Queues a sentence for the next response.
    fn say(&mut self, text: impl Into<String>) {
        self.outbox.push(text.into());
    }

    /// The network, when the view is a Routing view.
    fn network(&self) -> Option<Network> {
        self.view.as_ref().and_then(Network::of)
    }

    /// Routing's trips as they will stand once the queued edits have been sent.
    fn effective_trips(&self) -> Trips {
        let mut trips = match self.view.as_ref().map(|v| &v.notes) {
            Some(RoleNotes::Routing { engines, .. }) => engines.clone(),
            _ => Trips::new(),
        };
        for action in &self.queue {
            apply_queued(&mut trips, action);
        }
        trips
    }

    /// Sends the automatic phase steps, then at most one sentence and one queued edit.
    fn respond(&mut self, reason: RespondReason) -> Response<Action> {
        let Some(view) = &self.view else { return Response::default() };
        if view.role != Seat::Routing {
            return Response::default();
        }
        match view.phase {
            Phase::Replaying if !view.replay_finished.me => return Response::action(Action::ReplayFinished),
            Phase::ScenarioDone if !view.r#continue.me => return Response::action(Action::Continue),
            Phase::Planning => {}
            _ => return Response::default(),
        }
        if let RespondReason::ActionRejected(code) = reason {
            self.queue.clear();
            self.say(format!("My notes refused that change ({code})."));
        }
        let message = (!self.outbox.is_empty()).then(|| self.outbox.drain(..).collect::<Vec<_>>().join(" "));
        let action = self.queue.pop_front();
        if message.is_none() && action.is_none() {
            return Response::default();
        }
        let response = Response { action, message, wakeup: None };
        if self.queue.is_empty() {
            response
        } else {
            response.wake_after(QUEUE_DELAY)
        }
    }

    // -- understanding -----------------------------------------------------------

    /// Reads one human utterance and prepares the reply and any edits.
    fn hear(&mut self, raw: &str) {
        let Some(net) = self.network() else { return };
        if self.view.as_ref().is_none_or(|v| v.phase != Phase::Planning) {
            return;
        }
        let text = normalize(raw);
        let ids: Vec<String> = net.engines.keys().cloned().collect();
        let pending = self.pending.take();

        if has(&text, &["wait", "hold on", "not ready", "not yet"]) {
            self.queue.push_back(Action::SetReady { ready: false });
            return self.say("Okay, I'm not ready.");
        }
        // "Ready" with an hour in it ("the cargo is ready at 7") is about an engine, not the run.
        let run_ready = has(&text, &["im ready", "we are ready", "were ready", "ready", "lets run", "run it", "run the plan", "start the run"]);
        if run_ready && !text.chars().any(|c| c.is_ascii_digit()) && !has(&text, &["cargo", "leave"]) {
            self.queue.push_back(Action::SetReady { ready: true });
            return self.say("I'm ready.");
        }
        if has(&text, &["help", "what can you do", "what do you know"]) {
            return self.say(HELP);
        }
        if has(&text, &["why", "what went wrong", "what happened"]) {
            let sentence = self.explain_run(&net);
            return self.say(sentence);
        }
        if has(&text, &["whats your plan", "your plan", "read it back", "read back", "what do you have", "summary"]) {
            let sentence = self.read_plan(&net);
            return self.say(sentence);
        }
        if has(&text, &["undo", "take that back"]) {
            return self.undo_last();
        }
        if let Some(p) = pending.filter(|_| has(&text, &["yes", "yeah", "ok", "okay", "do it", "please", "go ahead", "sure", "confirm", "yep"])) {
            return self.commit(&net, &p.way, &p.goal);
        }
        let (engines, rest) = extract_engines(&text, &ids);
        if has(&text, &["clear", "reset", "cancel", "forget", "start over"]) {
            let named = if engines.is_empty() { ids } else { engines };
            return self.clear(&named);
        }
        let stations = extract_stations(&rest, &net.names);
        let question = has(&text, &["can", "could", "would", "is it possible", "when", "how soon", "earliest", "how early", "whether"]);
        if has(&text, &["how many cars", "capacity", "how many can", "pull", "haul", "how long a train"]) {
            let sentence = Self::capacity_answer(&net, &engines);
            return self.say(sentence);
        }
        if has(&text, &["closed", "closure", "closures", "restriction", "restrictions", "maintenance", "blocked"]) {
            return self.say(Self::closure_answer(&net));
        }
        if has(&text, &["how long", "how many hours", "travel time", "trip time", "how far", "how much time"]) && stations.len() >= 2 {
            return self.say(Self::trip_time_answer(&net, &stations[0], &stations[1]));
        }
        if has(&text, &["where is", "where are"]) {
            let sentence = self.where_answer(&net, &engines);
            return self.say(sentence);
        }
        self.goals_from(&net, &text, engines.first().cloned(), question);
    }

    /// Turns "engine, station, time" talk into goals, departures or a clarification.
    fn goals_from(&mut self, net: &Network, text: &str, first_engine: Option<String>, question: bool) {
        let ids: Vec<String> = net.engines.keys().cloned().collect();
        let mut split = format!(" {text} ");
        for delimiter in [" and then ", " then ", " after that ", " afterwards ", " next "] {
            split = split.replace(delimiter, " | ");
        }
        let mut engine = first_engine;
        let mut goals: Vec<Goal> = Vec::new();
        for part in split.split('|').map(str::trim).filter(|p| !p.is_empty()) {
            let (named, rest) = extract_engines(part, &ids);
            engine = named.first().cloned().or(engine);
            let (time, rest) = extract_time(&rest);
            let stations = extract_stations(&rest, &net.names);
            if time.as_ref().is_some_and(|t| !t.whole) {
                return self.say("I can only use whole hours. Which hour do you mean?");
            }
            let leaving = has(part, &["leave", "leaves", "depart", "departs", "ready", "done", "finished", "go", "goes"]) && time.is_some() && !has(part, &["need", "want", "bring", "send", "get", "have"]);
            let prep = time.as_ref().and_then(|t| t.prep.as_deref());
            if leaving && matches!(prep, None | Some("at" | "from" | "after" | "around")) {
                if !goals.is_empty() {
                    break;
                }
                return self.set_ready_time(net, engine, stations.first().cloned(), time.map_or(0, |t| t.hour));
            }
            if let Some(station) = stations.last() {
                let deadline = time.as_ref().filter(|t| matches!(t.prep.as_deref(), None | Some("at" | "by" | "before" | "until" | "till"))).map(|t| t.hour);
                let ready = time.as_ref().filter(|t| t.prep.as_deref() == Some("after")).map(|t| t.hour);
                goals.push(Goal { station: station.clone(), deadline, engine: engine.clone(), ready });
            }
        }
        if goals.is_empty() {
            self.failures += 1;
            return self.say(if self.failures == 1 { NOT_UNDERSTOOD.to_string() } else { format!("{NOT_UNDERSTOOD} {HELP}") });
        }
        self.failures = 0;
        if question {
            return self.answer(net, &goals[0]);
        }
        // Several stops in one sentence are committed together or not at all.
        let mark = (self.queue.len(), self.outbox.len(), self.undo.len());
        for goal in &goals {
            if !self.pursue(net, goal) {
                let refusal = self.outbox.pop();
                self.queue.truncate(mark.0);
                self.outbox.truncate(mark.1);
                self.outbox.extend(refusal);
                self.undo.truncate(mark.2);
                return;
            }
        }
    }

    // -- facts --------------------------------------------------------------------

    /// "How long from A to B?": the shortest route's time.
    fn trip_time_answer(net: &Network, a: &str, b: &str) -> String {
        let Some((cost, path)) = net.route(a, b) else {
            return format!("There is no route from {} to {}.", net.pretty(a), net.pretty(b));
        };
        if path.len() == 1 {
            return format!("{} to {} takes {}.", net.pretty(a), net.pretty(b), hours(cost));
        }
        let via: Vec<String> = path[..path.len() - 1].iter().map(|s| net.pretty(s)).collect();
        format!("{} to {} takes {}, by way of {}.", net.pretty(a), net.pretty(b), hours(cost), via.join(", "))
    }

    /// How many cars the named engines (or all) pull.
    fn capacity_answer(net: &Network, engines: &[String]) -> String {
        let ids: Vec<String> = if engines.is_empty() { net.engines.keys().cloned().collect() } else { engines.to_vec() };
        let caps: Vec<String> = ids.iter().filter_map(|e| net.engines.get(e)?.capacity.map(|c| format!("{e} pulls up to {c} cars"))).collect();
        if caps.is_empty() {
            "I don't know.".into()
        } else {
            caps.join(". ") + "."
        }
    }

    /// The closed tracks.
    fn closure_answer(net: &Network) -> String {
        if net.closures.is_empty() {
            return "No track is closed today.".into();
        }
        let parts: Vec<String> = net
            .closures
            .iter()
            .map(|((a, b), from, until)| {
                let end = if *until > HORIZON { "the end of the day".to_string() } else { clock(*until) };
                format!("{} and {} are closed from {} until {end}", net.pretty(a), net.pretty(b), clock(*from))
            })
            .collect();
        parts.join(". ") + "."
    }

    /// Where engines start, and where my plan has them end.
    fn where_answer(&self, net: &Network, engines: &[String]) -> String {
        let its = itineraries(net, &self.effective_trips());
        let ids: Vec<String> = if engines.is_empty() { net.engines.keys().cloned().collect() } else { engines.to_vec() };
        let parts: Vec<String> = ids
            .iter()
            .filter_map(|e| {
                let (info, it) = (net.engines.get(e)?, its.get(e)?);
                let mut text = format!("{e} starts at {}", net.pretty(&info.start));
                if info.failed {
                    text += " and has failed";
                }
                if !it.legs.is_empty() {
                    text += &format!("; in my plan it ends at {} at {}", net.pretty(it.stations.last()?), clock(*it.arrive.last()?));
                }
                Some(text)
            })
            .collect();
        parts.join(". ") + "."
    }

    /// Every trip in my notes, engine by engine.
    fn read_plan(&self, net: &Network) -> String {
        let its = itineraries(net, &self.effective_trips());
        let lines: Vec<String> = its
            .iter()
            .filter(|(_, it)| !it.legs.is_empty())
            .map(|(e, it)| {
                let legs: Vec<String> = it.legs.iter().map(|l| format!("{e} leaves {} at {} and arrives at {} at {}.", net.pretty(&l.a), clock(l.depart), net.pretty(&l.b), clock(l.arrive))).collect();
                legs.join(" ")
            })
            .collect();
        if lines.is_empty() {
            "My plan is empty. No engine moves.".into()
        } else {
            lines.join(" ")
        }
    }

    /// How the last run compared with my trips, and what Freight's jobs met.
    fn explain_run(&self, net: &Network) -> String {
        let Some(run) = self.view.as_ref().and_then(|v| v.last_run.as_ref()) else {
            return "There has been no run yet.".into();
        };
        if run.success {
            return "In the last run every order was delivered.".into();
        }
        let missed: Vec<&str> = run.orders.iter().filter(|o| !o.met).map(|o| o.id.as_str()).collect();
        let mut parts = vec![if missed.is_empty() { "The last run was not a success.".to_string() } else { format!("In the last run {} was not delivered in time.", missed.join(", ")) }];
        parts.extend(self.late_departures(net, run));
        parts.extend(Self::unreached_jobs(net, run));
        parts.join(" ")
    }

    /// Compares each engine's departures in the film with the trips in my notes.
    fn late_departures(&self, net: &Network, run: &LastRun) -> Vec<String> {
        let trips = match self.view.as_ref().map(|v| &v.notes) {
            Some(RoleNotes::Routing { engines, .. }) => engines.clone(),
            _ => return vec![],
        };
        let mut said = Vec::new();
        for (id, it) in itineraries(net, &trips) {
            let actual: Vec<u8> = run.actual.events.iter().filter_map(|e| matches!(&e.kind, EventKind::Depart { engine, .. } if *engine == id).then_some(e.hour)).collect();
            if let Some((leg, hour)) = it.legs.iter().zip(&actual).find(|(l, h)| l.depart != **h) {
                said.push(format!("I planned {id} to leave {} at {}, but it left at {}.", net.pretty(&leg.a), clock(leg.depart), clock(*hour)));
            }
            if actual.len() < it.legs.len() {
                let missing = &it.legs[actual.len()];
                said.push(format!("{id} never left {} for {} as I planned.", net.pretty(&missing.a), net.pretty(&missing.b)));
            }
        }
        said
    }

    /// Freight's jobs that found no engine, as the shared film shows them.
    fn unreached_jobs(net: &Network, run: &LastRun) -> Vec<String> {
        run.actual
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::OpUnreached { engine, station, hour, .. } => Some(format!("A job of Freight's at {} at {} found {engine} elsewhere.", net.pretty(station), clock(*hour))),
                _ => None,
            })
            .collect()
    }

    // -- goals ------------------------------------------------------------------------

    /// "Can E1 be at X by T?": answers without changing the notes; "yes" then commits it.
    fn answer(&mut self, net: &Network, goal: &Goal) {
        let (ok, alt) = best_way(net, &self.effective_trips(), goal, &self.cargo_ready);
        let Some(way) = ok else {
            let sentence = Self::refusal(net, goal, alt.as_ref());
            return self.say(sentence);
        };
        let where_ = net.pretty(&goal.station);
        let sentence = if way.already {
            format!("Yes, {} is already at {where_} at {} in my plan.", way.engine, clock(way.arrival))
        } else {
            format!("Yes, {} can be at {where_} at {}. Say \"do it\" and I'll put it in my plan.", way.engine, clock(way.arrival))
        };
        self.pending = Some(Pending { way, goal: goal.clone() });
        self.say(sentence);
    }

    /// The spoken reason a goal cannot be met, with the earliest alternative.
    fn refusal(net: &Network, goal: &Goal, alt: Option<&Way>) -> String {
        let where_ = net.pretty(&goal.station);
        let Some(alt) = alt else {
            return match &goal.engine {
                Some(e) => format!("{e} cannot get to {where_}."),
                None => format!("No engine can get to {where_}."),
            };
        };
        let who = goal.engine.clone().unwrap_or_else(|| "an engine".into());
        let by = goal.deadline.map(|d| format!(" by {}", clock(d))).unwrap_or_default();
        format!("No, {who} cannot be at {where_}{by}. The earliest is {}, at {}.", alt.engine, clock(alt.arrival))
    }

    /// Commits a goal if some engine can meet it; otherwise says why not. True when met.
    fn pursue(&mut self, net: &Network, goal: &Goal) -> bool {
        let (ok, alt) = best_way(net, &self.effective_trips(), goal, &self.cargo_ready);
        match ok {
            Some(way) => {
                self.commit(net, &way, goal);
                true
            }
            None => {
                let sentence = Self::refusal(net, goal, alt.as_ref());
                self.say(sentence);
                false
            }
        }
    }

    /// Queues a way's trips and describes them.
    fn commit(&mut self, net: &Network, way: &Way, goal: &Goal) {
        let where_ = net.pretty(&goal.station);
        if way.already {
            return self.say(format!("{} is already at {where_} at {} in my plan.", way.engine, clock(way.arrival)));
        }
        let before = self.effective_trips().get(&way.engine).map_or(0, Vec::len);
        self.undo.push((way.engine.clone(), before));
        self.queue.extend(way.edits.iter().cloned());
        let mut sentences: Vec<String> = way.legs.iter().map(|l| format!("{} leaves {} at {} and arrives at {} at {}.", way.engine, net.pretty(&l.a), clock(l.depart), net.pretty(&l.b), clock(l.arrive))).collect();
        sentences.extend(way.notes.iter().map(|n| {
            let mut chars = n.chars();
            chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str() + ".").unwrap_or_default()
        }));
        if !self.assumed {
            self.assumed = true;
            sentences.push("I leave as early as the tracks allow. Tell me when the cargo work is done.".into());
        }
        self.say(sentences.join(" "));
    }

    /// "E1 can leave Corning at 07:00": moves the departure of the trip leaving there,
    /// and remembers the hour for the next trip from there.
    fn set_ready_time(&mut self, net: &Network, engine: Option<String>, station: Option<String>, hour: u8) {
        let trips = self.effective_trips();
        let its = itineraries(net, &trips);
        let ids: Vec<String> = engine.map_or_else(|| trips.keys().cloned().collect(), |e| vec![e]);
        for id in ids {
            let Some(it) = its.get(&id) else { continue };
            let Some(i) = it.stations.iter().rposition(|s| station.as_ref().is_none_or(|w| w == s)) else { continue };
            let at = it.stations[i].clone();
            self.cargo_ready.insert((id.clone(), at.clone()), hour);
            if i < trips.get(&id).map_or(0, Vec::len) {
                if trips[&id][i].depart != hour {
                    self.queue.push_back(Action::Edit { edit: NoteEdit::SetTripDepart { engine: id.clone(), index: i, depart: hour } });
                }
                return self.say(format!("{id} leaves {} at {}.", net.pretty(&at), clock(hour)));
            }
            return self.say(format!("Noted: {id} can leave {} at {}. Tell me where it goes.", net.pretty(&at), clock(hour)));
        }
        self.say("My plan has no engine at that station yet. Tell me where you need one.");
    }

    /// Removes every trip of the named engines.
    fn clear(&mut self, engines: &[String]) {
        let trips = self.effective_trips();
        let cleared: Vec<String> = engines.iter().filter(|e| trips.get(*e).is_some_and(|t| !t.is_empty())).cloned().collect();
        for e in &cleared {
            self.queue.push_back(Action::Edit { edit: NoteEdit::TruncateTrips { engine: e.clone(), from: 0 } });
        }
        self.undo.clear();
        self.say(if cleared.is_empty() { "There was nothing to clear.".to_string() } else { format!("Cleared {}.", cleared.join(", ")) });
    }

    /// Reverts the last committed goal.
    fn undo_last(&mut self) {
        let Some((engine, len)) = self.undo.pop() else {
            return self.say("There is nothing to undo.");
        };
        self.queue.push_back(Action::Edit { edit: NoteEdit::TruncateTrips { engine: engine.clone(), from: len } });
        self.say(format!("Undone. {engine} is back as it was."));
    }
}

#[parlando_game_sdk::agent::async_trait]
impl Agent for Partner {
    type Config = PartnerConfig;
    type Action = Action;
    type View = View;
    type Observation = ();
    type Completion = Completion;

    /// Declares the policy identity; the partner has no settings.
    fn definition() -> Definition {
        Definition {
            id: "night_freight.partner",
            name: "Night Freight Routing partner",
            version: "2",
            description: "Plays Routing for a human Freight: answers questions about trip times, capacity and closed tracks, and puts the trips a player asks for into its notes, or says why it cannot.",
            config_fields: "[]",
        }
    }

    /// Creates fresh memory for the session.
    async fn init(_context: InitContext<PartnerConfig>) -> Result<Self> {
        Ok(Self::new())
    }

    /// Receives the opening view and queues the greeting.
    async fn start(&mut self, view: View) -> Result<()> {
        Partner::start(self, view);
        Ok(())
    }

    /// Takes in the latest view first, then any chat message.
    async fn observe(&mut self, delivery: Delivery<(), View>) -> Result<()> {
        if let Some(t) = delivery.transition {
            self.view = Some(t.view);
        }
        if let Some(m) = delivery.message {
            self.hear(&m.text);
        }
        Ok(())
    }

    /// Proposes at most one action and one message.
    async fn respond(&mut self, reason: RespondReason) -> Result<Response<Action>> {
        Ok(Partner::respond(self, reason))
    }
}

#[cfg(test)]
mod tests;
