//! The railway as Routing knows it, and the planner that answers "get an engine there".
//!
//! This unit owns Routing's reading of its own view (trip times, closed tracks,
//! engines) and the deterministic choices built on it: the shortest route, the
//! earliest legal departure of a trip, and the engine that can reach a station
//! first. The dialogue unit (`partner.rs`) relies on these guarantees:
//!
//! * Everything is computed from Routing's own view: its briefing, the shared
//!   map and its own trips. Nothing here can learn Freight's facts.
//! * Ties are broken by station and engine id, so the same request on the same
//!   view always gives the same answer.
//! * A [`Way`] never changes the notes by itself; its `edits` are the actions the
//!   caller sends, in order, and are valid against the notes they were planned from
//!   (each trip leaves no earlier than the engine arrives).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

use crate::notes::{NoteEdit, Trip, MAX_TRIPS};
use crate::{Action, Briefing, View};

/// What Routing knows of one engine.
#[derive(Clone, Debug)]
pub struct EngineInfo {
    /// Where the engine starts.
    pub start: String,
    /// The hour from which it may operate.
    pub available_from: u8,
    /// Whether it has failed.
    pub failed: bool,
    /// How many cars it pulls.
    pub capacity: Option<u8>,
}

/// Trip times, closed tracks and engines, read from Routing's own view.
#[derive(Clone, Debug)]
pub struct Network {
    /// `(station id, lower-case name)` in map order.
    pub names: Vec<(String, String)>,
    /// Trip time of each track, keyed by its two stations in sorted order.
    pub travel: BTreeMap<(String, String), u8>,
    /// Closed windows: `(track, first closed hour, first open hour)`.
    pub closures: Vec<((String, String), u8, u8)>,
    /// Engines by id.
    pub engines: BTreeMap<String, EngineInfo>,
}

/// The key of a track: its two stations in sorted order.
pub fn edge(a: &str, b: &str) -> (String, String) {
    if a <= b {
        (a.into(), b.into())
    } else {
        (b.into(), a.into())
    }
}

impl Network {
    /// Builds the network from a Routing role view; `None` for any other role.
    pub fn of(view: &View) -> Option<Self> {
        let Briefing::Routing { travel_times, restrictions, capacities, .. } = &view.briefing else {
            return None;
        };
        Some(Self {
            names: view.map.stations.iter().map(|s| (s.id.clone(), s.name.to_lowercase())).collect(),
            travel: travel_times.iter().map(|e| (edge(&e.a, &e.b), e.hours)).collect(),
            closures: restrictions.iter().map(|r| (edge(&r.a, &r.b), r.from_hour, r.until_hour)).collect(),
            engines: view
                .map
                .engines
                .iter()
                .map(|e| {
                    let capacity = capacities.iter().find(|c| c.engine == e.id).map(|c| c.capacity);
                    (e.id.clone(), EngineInfo { start: e.station.clone(), available_from: e.available_from.unwrap_or(0), failed: e.failed, capacity })
                })
                .collect(),
        })
    }

    /// The display name of a station, capitalised.
    pub fn pretty(&self, station: &str) -> String {
        let name = self.names.iter().find(|(id, _)| id == station).map_or(station, |(_, n)| n.as_str());
        let mut chars = name.chars();
        chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
    }

    /// The stations joined to `station` by one track, in id order.
    pub fn neighbours(&self, station: &str) -> Vec<String> {
        let mut out: Vec<String> = self
            .travel
            .keys()
            .filter_map(|(a, b)| if a == station { Some(b.clone()) } else if b == station { Some(a.clone()) } else { None })
            .collect();
        out.sort();
        out
    }

    /// The trip time of one track.
    pub fn hours(&self, a: &str, b: &str) -> Option<u8> {
        self.travel.get(&edge(a, b)).copied()
    }

    /// The shortest route from `a` to `b` by trip time: its hours and the stations after `a`.
    pub fn route(&self, a: &str, b: &str) -> Option<(u32, Vec<String>)> {
        let mut best: BTreeMap<String, u32> = BTreeMap::from([(a.to_string(), 0)]);
        let mut prev: BTreeMap<String, String> = BTreeMap::new();
        let mut heap = BinaryHeap::from([Reverse((0u32, a.to_string()))]);
        while let Some(Reverse((cost, here))) = heap.pop() {
            if here == b {
                let mut path = Vec::new();
                let mut at = here;
                while at != a {
                    path.push(at.clone());
                    at = prev[&at].clone();
                }
                path.reverse();
                return Some((cost, path));
            }
            if cost > best.get(&here).copied().unwrap_or(u32::MAX) {
                continue;
            }
            for next in self.neighbours(&here) {
                let c = cost + u32::from(self.hours(&here, &next).unwrap_or(0));
                let known = best.get(&next).copied().unwrap_or(u32::MAX);
                let better_tie = c == known && prev.get(&next).is_none_or(|p| here < *p);
                if c < known || better_tie {
                    best.insert(next.clone(), c);
                    prev.insert(next.clone(), here.clone());
                    heap.push(Reverse((c, next)));
                }
            }
        }
        None
    }
}

/// One trip of one engine along one track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leg {
    /// The engine.
    pub engine: String,
    /// Where it leaves from.
    pub a: String,
    /// Where it goes.
    pub b: String,
    /// The hour it leaves.
    pub depart: u8,
    /// The hour it arrives.
    pub arrive: u8,
}

/// An engine's trips read as stays: each station with its arrival hour, and the legs between.
#[derive(Clone, Debug, Default)]
pub struct Itinerary {
    /// The stations in order, starting with the engine's own.
    pub stations: Vec<String>,
    /// The hour the engine arrives at each station.
    pub arrive: Vec<u8>,
    /// The trips as written.
    pub legs: Vec<Leg>,
}

/// Routing's trips: engine id to its trips.
pub type Trips = BTreeMap<String, Vec<Trip>>;

/// Reads every engine's trips as stays and legs, as written. Reading stops at a
/// trip that does not follow a track.
pub fn itineraries(net: &Network, trips: &Trips) -> BTreeMap<String, Itinerary> {
    let mut result = BTreeMap::new();
    for (id, list) in trips {
        let Some(info) = net.engines.get(id) else { continue };
        let mut it = Itinerary { stations: vec![info.start.clone()], arrive: vec![info.available_from], legs: vec![] };
        for trip in list {
            let here = it.stations.last().cloned().unwrap_or_default();
            let Some(hours) = net.hours(&here, &trip.to) else { break };
            let arrive = trip.depart.saturating_add(hours);
            it.legs.push(Leg { engine: id.clone(), a: here, b: trip.to.clone(), depart: trip.depart, arrive });
            it.stations.push(trip.to.clone());
            it.arrive.push(arrive);
        }
        result.insert(id.clone(), it);
    }
    result
}

/// The earliest hour at or after `ready` at which a train may enter the track `a`-`b`,
/// with the reason of the last delay (a closed track, or another train on it).
pub fn earliest_departure(net: &Network, a: &str, b: &str, ready: u8, others: &[Leg]) -> (u8, Option<String>) {
    let track = edge(a, b);
    let hours = net.hours(a, b).unwrap_or(0);
    let (mut t, mut why) = (ready, None);
    for _ in 0..100 {
        let mut moved = false;
        for (e, from, until) in &net.closures {
            if *e == track && *from <= t && t < *until {
                why = Some(format!("the track between {} and {} is closed until {}", net.pretty(a), net.pretty(b), clock(*until)));
                (t, moved) = (*until, true);
            }
        }
        for leg in others {
            if edge(&leg.a, &leg.b) == track && t < leg.arrive && t + hours > leg.depart {
                why = Some(format!("{} is on the track until {}", leg.engine, clock(leg.arrive)));
                (t, moved) = (leg.arrive, true);
            }
        }
        if !moved {
            break;
        }
    }
    (t, why)
}

/// Formats a game hour as a 24-hour clock time, for example `07:00`.
pub fn clock(hour: u8) -> String {
    format!("{hour:02}:00")
}

/// A request to have an engine at a station.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    /// The station.
    pub station: String,
    /// The latest acceptable arrival hour, if the human gave one.
    pub deadline: Option<u8>,
    /// The engine, if the human named one.
    pub engine: Option<String>,
    /// The earliest the engine may leave where it is ("after 7").
    pub ready: Option<u8>,
}

/// One engine's way of meeting a goal.
#[derive(Clone, Debug)]
pub struct Way {
    /// The engine.
    pub engine: String,
    /// The hour it is at the station.
    pub arrival: u8,
    /// The edits that write the trips into Routing's notes.
    pub edits: Vec<Action>,
    /// The trips those edits write.
    pub legs: Vec<Leg>,
    /// Sentences about delays the tracks force.
    pub notes: Vec<String>,
    /// Whether the engine is already there in the notes (no edits).
    pub already: bool,
}

/// The way engine `id` can reach the goal station, or `None` if it cannot at all.
///
/// New trips continue from the engine's last station. The first leaves no earlier
/// than the engine arrived there, the hour the human gave ("after 7") and any hour
/// the human said the cargo work there is done; every leg also waits out closed
/// tracks and trains already on the track.
pub fn way_for(net: &Network, trips: &Trips, its: &BTreeMap<String, Itinerary>, id: &str, goal: &Goal, cargo_ready: &BTreeMap<(String, String), u8>) -> Option<Way> {
    let it = its.get(id)?;
    if net.engines.get(id)?.failed {
        return None;
    }
    for (station, arrive) in it.stations.iter().zip(&it.arrive) {
        if *station == goal.station && goal.deadline.is_none_or(|d| *arrive <= d) {
            return Some(Way { engine: id.into(), arrival: *arrive, edits: vec![], legs: vec![], notes: vec![], already: true });
        }
    }
    let last = it.stations.len() - 1;
    let (_, path) = net.route(&it.stations[last], &goal.station)?;
    if trips.get(id).map_or(0, Vec::len) + path.len() > MAX_TRIPS {
        return None;
    }
    let others: Vec<Leg> = its.iter().filter(|(other, _)| other.as_str() != id).flat_map(|(_, o)| o.legs.clone()).collect();
    let mut here = it.stations[last].clone();
    let mut t = it.arrive[last].max(goal.ready.unwrap_or(0)).max(cargo_ready.get(&(id.to_string(), here.clone())).copied().unwrap_or(0));
    let (mut edits, mut legs, mut notes) = (vec![], vec![], vec![]);
    for next in path {
        let (depart, why) = earliest_departure(net, &here, &next, t, &others);
        if let Some(why) = why {
            notes.push(format!("{id} waits at {} because {why}", net.pretty(&here)));
        }
        edits.push(Action::Edit { edit: NoteEdit::AddTrip { engine: id.into(), depart, to: next.clone() } });
        let arrive = depart + net.hours(&here, &next).unwrap_or(0);
        legs.push(Leg { engine: id.into(), a: here.clone(), b: next.clone(), depart, arrive });
        (here, t) = (next, arrive);
    }
    Some(Way { engine: id.into(), arrival: t, edits, legs, notes, already: false })
}

/// Returns the way that meets the goal, and the best way ignoring its deadline.
///
/// The first is `None` when no engine meets the deadline; the second then gives the
/// earliest alternative. With a named engine only that engine is tried. Engines
/// compare by arrival hour, then by id.
pub fn best_way(net: &Network, trips: &Trips, goal: &Goal, cargo_ready: &BTreeMap<(String, String), u8>) -> (Option<Way>, Option<Way>) {
    let its = itineraries(net, trips);
    let ids: Vec<String> = match &goal.engine {
        Some(e) => vec![e.clone()],
        None => net.engines.keys().cloned().collect(),
    };
    let free = Goal { deadline: None, ..goal.clone() };
    let pick = |g: &Goal| ids.iter().filter_map(|id| way_for(net, trips, &its, id, g, cargo_ready)).min_by_key(|w| (w.arrival, w.engine.clone()));
    let ok = ids
        .iter()
        .filter_map(|id| way_for(net, trips, &its, id, goal, cargo_ready))
        .filter(|w| goal.deadline.is_none_or(|d| w.arrival <= d))
        .min_by_key(|w| (w.arrival, w.engine.clone()));
    (ok, pick(&free))
}

/// Applies a queued trip edit to a copy of Routing's notes; other actions change nothing.
pub fn apply_queued(trips: &mut Trips, action: &Action) {
    let Action::Edit { edit } = action else { return };
    match edit {
        NoteEdit::AddTrip { engine, depart, to } => trips.entry(engine.clone()).or_default().push(Trip { depart: *depart, to: to.clone() }),
        NoteEdit::TruncateTrips { engine, from } => trips.entry(engine.clone()).or_default().truncate(*from),
        NoteEdit::SetTripDepart { engine, index, depart } => {
            if let Some(trip) = trips.entry(engine.clone()).or_default().get_mut(*index) {
                trip.depart = *depart;
            }
        }
        NoteEdit::AddJob { .. } | NoteEdit::RemoveJob { .. } => {}
    }
}
