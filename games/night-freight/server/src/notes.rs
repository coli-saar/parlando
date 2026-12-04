//! Notes: the two time-anchored plans, their edits, and what they mean together.
//!
//! Each role owns one half of the joint plan and writes it in hours.
//!
//! * **Routing** owns where each engine is and when: per engine a list of
//!   [`Trip`]s, each leaving the engine's current station at an hour for an
//!   adjacent station. An engine with no trips stays where it is.
//! * **Freight** owns what happens inside the stations: a list of [`Job`]s,
//!   each an [`Op`] done by one engine at one station starting at one hour.
//!
//! The two halves meet only on the clock. [`compile`] turns the pair into the
//! executable [`Plan`] the simulator runs: Routing's trips become stops with
//! departure hours, and a job is attached, as an op that may not start before
//! its hour, to the stop at which its engine stands at that hour. A job whose
//! engine is elsewhere is returned as [`Unreached`] and never runs. A joint
//! plan therefore fails only where the hours or the cargo do not fit.
//!
//! Each role also gets a **projection** of its own notes ([`freight_projection`],
//! [`routing_projection`]), the data behind the planning grids and behind the
//! scripted partners. A projection is a function of the viewer's own notes and
//! the facts that role already holds, so it never discloses the partner's
//! side: Freight's projection assumes every engine is where its jobs need it
//! (trip times and capacity are Routing's facts), and Routing's knows nothing
//! of cargo.
//!
//! Edits are validated completely before they mutate and only against facts
//! both roles share, plus the editor's own, so a rejection never discloses
//! the partner's private facts. After any accepted edit every engine's trips
//! form a chain of adjacent stations in which no trip leaves before the
//! engine has arrived, no engine has more than [`MAX_TRIPS`] trips, there are
//! at most [`MAX_JOBS`] jobs, and counts and hours are in range.

use std::collections::{BTreeMap, BTreeSet};

use parlando_game_sdk::GameValue;
use serde::{Deserialize, Serialize};

use crate::plan::{Depart, Op, Plan, Stop, MAX_COUNT};
use crate::sim::{simulate_hourly, EventKind, FailReason, Merged, Unreached};
use crate::world::{Car, EngineId, EngineState, Network, OrderState, StationId, World};

/// Maximum number of trips of one engine.
pub const MAX_TRIPS: usize = 12;
/// Maximum number of Freight jobs.
pub const MAX_JOBS: usize = 24;
/// Travel time Freight's projection assumes between any two stations. Freight
/// does not know the real trip times, so the projection only keeps an engine
/// from being in two places at once.
const ASSUMED_TRIP_HOURS: u8 = 1;
/// Capacity Freight's projection assumes: Freight does not know the real one.
const ASSUMED_CAPACITY: u8 = 9;

/// One trip of an engine: it leaves its current station at `depart` for the
/// adjacent station `to`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct Trip {
    /// The hour the engine leaves.
    pub depart: u8,
    /// The station it goes to.
    pub to: StationId,
}

/// Routing's notes: each engine's trips in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct RoutingNotes {
    /// Trips per engine id. Every engine of the world is present.
    pub engines: BTreeMap<EngineId, Vec<Trip>>,
}

/// One job of Freight: `engine` does `op` at `station`, starting at `hour`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct Job {
    /// The engine that does the work.
    pub engine: EngineId,
    /// The station where it is done.
    pub station: StationId,
    /// The hour the work starts.
    pub hour: u8,
    /// The work.
    pub op: Op,
}

/// Freight's notes: the jobs, in the order they were written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct FreightNotes {
    /// All jobs. Jobs of one engine in the same hour run in this order.
    pub jobs: Vec<Job>,
}

/// Both halves: the state of a session and the reference or naive plans of a scenario.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct JointNotes {
    /// Routing's half.
    #[serde(default)]
    pub routing: RoutingNotes,
    /// Freight's half.
    #[serde(default)]
    pub freight: FreightNotes,
}

/// Which role an edit belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// Trips.
    Routing,
    /// Jobs.
    Freight,
}

/// One edit to a player's own notes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NoteEdit {
    /// Routing: append a trip to an adjacent station.
    AddTrip {
        /// The engine.
        engine: EngineId,
        /// The hour it leaves, not before it arrives.
        depart: u8,
        /// The station it goes to.
        to: StationId,
    },
    /// Routing: change the departure hour of an existing trip.
    SetTripDepart {
        /// The engine.
        engine: EngineId,
        /// Zero-based trip index.
        index: usize,
        /// The new hour; later trips must still leave after the engine arrives.
        depart: u8,
    },
    /// Routing: remove trip `from` and all later trips of the engine.
    TruncateTrips {
        /// The engine.
        engine: EngineId,
        /// Zero-based index of the first trip to remove.
        from: usize,
    },
    /// Freight: add a job.
    AddJob {
        /// The engine that does the work.
        engine: EngineId,
        /// The station where it is done.
        station: StationId,
        /// The hour the work starts.
        hour: u8,
        /// The work.
        op: Op,
    },
    /// Freight: remove a job.
    RemoveJob {
        /// Zero-based index into the job list.
        index: usize,
    },
}

impl NoteEdit {
    /// The role that owns the notes this edit changes.
    pub fn owner(&self) -> Owner {
        match self {
            NoteEdit::AddTrip { .. } | NoteEdit::SetTripDepart { .. } | NoteEdit::TruncateTrips { .. } => Owner::Routing,
            NoteEdit::AddJob { .. } | NoteEdit::RemoveJob { .. } => Owner::Freight,
        }
    }
}

/// The facts an edit is validated against.
pub struct EditContext<'a> {
    /// The world: map, engines and their start hours.
    pub world: &'a World,
    /// Order ids Freight knows; `None` for Routing, who does not know the
    /// orders, so no order is ever rejected on Routing's behalf.
    pub orders: Option<BTreeSet<&'a str>>,
}

/// An interval in which an engine stands in a station.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct Stay {
    /// The station.
    pub station: StationId,
    /// The hour the engine arrives (its start hour for the first stay).
    pub arrive: u8,
    /// The hour it leaves; `None` for the last stay, where it remains.
    pub depart: Option<u8>,
}

/// The engine's trips read as consecutive stays. Reading stops at the first
/// trip that does not follow a track.
pub fn stays(world: &World, engine: &EngineState, trips: &[Trip]) -> Vec<Stay> {
    let mut out = Vec::new();
    let mut station = engine.station.clone();
    let mut arrive = engine.arrived_at.max(engine.available_from);
    for trip in trips {
        let Some(edge) = world.network.edge(&station, &trip.to) else {
            break;
        };
        out.push(Stay { station: station.clone(), arrive, depart: Some(trip.depart) });
        arrive = trip.depart.saturating_add(edge.hours);
        station = trip.to.clone();
    }
    out.push(Stay { station, arrive, depart: None });
    out
}

/// Checks a whole trip list; on failure returns the index of the first
/// offending trip and the rejection code.
fn validate_trips(world: &World, engine: &EngineState, trips: &[Trip]) -> Result<(), (usize, &'static str)> {
    let mut station = engine.station.as_str();
    let mut arrive = engine.arrived_at.max(engine.available_from);
    for (i, trip) in trips.iter().enumerate() {
        if world.network.station(&trip.to).is_none() {
            return Err((i, "unknown_station"));
        }
        let Some(edge) = world.network.edge(station, &trip.to) else {
            return Err((i, "not_adjacent"));
        };
        if trip.depart > world.network.horizon {
            return Err((i, "invalid_hour"));
        }
        if trip.depart < arrive {
            return Err((i, "before_arrival"));
        }
        arrive = trip.depart.saturating_add(edge.hours);
        station = &trip.to;
    }
    Ok(())
}

/// Validates the cargo step of a job.
fn check_op(op: &Op, ctx: &EditContext) -> Result<(), &'static str> {
    match op {
        Op::Couple { kind, load, count } | Op::Uncouple { kind, load, count } => {
            if !(1..=MAX_COUNT).contains(count) {
                Err("invalid_count")
            } else if !load.fits(*kind) {
                Err("incompatible_load")
            } else {
                Ok(())
            }
        }
        Op::Load { count, .. } | Op::Process { count } => {
            if (1..=MAX_COUNT).contains(count) {
                Ok(())
            } else {
                Err("invalid_count")
            }
        }
        Op::Deliver { order } => match &ctx.orders {
            Some(orders) if !orders.contains(order.as_str()) => Err("unknown_order"),
            _ => Ok(()),
        },
    }
}

/// Applies one edit, or returns the rejection code and leaves the notes untouched.
///
/// The caller checks that the edit belongs to the actor ([`NoteEdit::owner`]).
pub fn apply_edit(notes: &mut JointNotes, edit: &NoteEdit, ctx: &EditContext) -> Result<(), &'static str> {
    let world = ctx.world;
    let engine_of = |id: &str| world.engine(id).ok_or("unknown_engine");
    match edit {
        NoteEdit::AddTrip { engine, depart, to } => {
            let state = engine_of(engine)?;
            let mut trips = notes.routing.engines.get(engine).cloned().unwrap_or_default();
            if trips.len() >= MAX_TRIPS {
                return Err("too_many_trips");
            }
            trips.push(Trip { depart: *depart, to: to.clone() });
            validate_trips(world, state, &trips).map_err(|(_, code)| code)?;
            notes.routing.engines.insert(engine.clone(), trips);
        }
        NoteEdit::SetTripDepart { engine, index, depart } => {
            let state = engine_of(engine)?;
            let mut trips = notes.routing.engines.get(engine).cloned().unwrap_or_default();
            let trip = trips.get_mut(*index).ok_or("index_out_of_range")?;
            if trip.depart == *depart {
                return Err("no_change");
            }
            trip.depart = *depart;
            validate_trips(world, state, &trips)
                .map_err(|(at, code)| if at > *index && code == "before_arrival" { "overlaps_next_trip" } else { code })?;
            notes.routing.engines.insert(engine.clone(), trips);
        }
        NoteEdit::TruncateTrips { engine, from } => {
            engine_of(engine)?;
            let trips = notes.routing.engines.entry(engine.clone()).or_default();
            if *from >= trips.len() {
                return Err("index_out_of_range");
            }
            trips.truncate(*from);
        }
        NoteEdit::AddJob { engine, station, hour, op } => {
            engine_of(engine)?;
            if world.network.station(station).is_none() {
                return Err("unknown_station");
            }
            if notes.freight.jobs.len() >= MAX_JOBS {
                return Err("too_many_jobs");
            }
            if *hour > world.network.horizon {
                return Err("invalid_hour");
            }
            check_op(op, ctx)?;
            notes.freight.jobs.push(Job { engine: engine.clone(), station: station.clone(), hour: *hour, op: op.clone() });
        }
        NoteEdit::RemoveJob { index } => {
            if *index >= notes.freight.jobs.len() {
                return Err("index_out_of_range");
            }
            notes.freight.jobs.remove(*index);
        }
    }
    Ok(())
}

/// Notes with no trips and no jobs: every engine of the world stays where it is.
pub fn empty_notes(world: &World) -> JointNotes {
    JointNotes {
        routing: RoutingNotes {
            engines: world.state.engines.iter().map(|e| (e.id.clone(), Vec::new())).collect(),
        },
        freight: FreightNotes::default(),
    }
}

/// Checks that scenario-supplied notes could have been written edit by edit.
pub fn check_notes(world: &World, notes: &JointNotes) -> Result<(), String> {
    let mut built = empty_notes(world);
    let orders: BTreeSet<&str> = world.state.orders.iter().map(|o| o.id.as_str()).collect();
    for (engine, trips) in &notes.routing.engines {
        for trip in trips {
            let edit = NoteEdit::AddTrip { engine: engine.clone(), depart: trip.depart, to: trip.to.clone() };
            apply_edit(&mut built, &edit, &EditContext { world, orders: None })
                .map_err(|code| format!("{engine}: trip to {} at {} rejected ({code})", trip.to, trip.depart))?;
        }
    }
    for job in &notes.freight.jobs {
        let edit = NoteEdit::AddJob { engine: job.engine.clone(), station: job.station.clone(), hour: job.hour, op: job.op.clone() };
        apply_edit(&mut built, &edit, &EditContext { world, orders: Some(orders.clone()) })
            .map_err(|code| format!("job of {} at {} rejected ({code})", job.engine, job.station))?;
    }
    Ok(())
}

/// Where each job's op sits in the executable plan: `(engine, stop, op index)` to job index.
type Origins = BTreeMap<(EngineId, usize, usize), usize>;

/// Builds the executable plan from stays and attaches the jobs to them.
///
/// A job goes to the first stay of its engine at its station that contains
/// its hour (`arrive <= hour <= depart`, a last stay has no end). Jobs are
/// attached in hour order, ties in list order, so that is also the order of
/// the ops at a stop. Jobs without such a stay are returned as [`Unreached`].
fn attach(stays_by: &BTreeMap<EngineId, Vec<Stay>>, jobs: &[Job]) -> (Plan, Vec<Unreached>, Origins) {
    let mut plan = Plan::default();
    for (engine, stays) in stays_by {
        let stops = stays
            .iter()
            .map(|s| Stop {
                depart: s.depart.map_or(Depart::Immediately, |hour| Depart::At { hour }),
                ..Stop::at(&s.station)
            })
            .collect();
        plan.engines.insert(engine.clone(), stops);
    }
    let mut order: Vec<usize> = (0..jobs.len()).collect();
    order.sort_by_key(|&i| (jobs[i].hour, i));
    let (mut unreached, mut origins) = (Vec::new(), Origins::new());
    for index in order {
        let job = &jobs[index];
        let stop = stays_by.get(&job.engine).and_then(|stays| {
            stays
                .iter()
                .position(|s| s.station == job.station && s.arrive <= job.hour && s.depart.is_none_or(|d| job.hour <= d))
        });
        match stop {
            Some(stop) => {
                let slot = &mut plan.engines.get_mut(&job.engine).expect("stays and plan share engines")[stop];
                origins.insert((job.engine.clone(), stop, slot.ops.len()), index);
                slot.ops.push(job.op.clone());
                slot.starts.push(job.hour);
            }
            None => unreached.push(Unreached {
                engine: job.engine.clone(),
                station: job.station.clone(),
                hour: job.hour,
                index,
                op: job.op.clone(),
            }),
        }
    }
    (plan, unreached, origins)
}

/// Turns Routing's trips and Freight's jobs into the plan that actually runs.
pub fn compile(world: &World, routing: &RoutingNotes, freight: &FreightNotes) -> Merged {
    let stays_by = world
        .state
        .engines
        .iter()
        .map(|e| {
            let trips = routing.engines.get(&e.id).map(Vec::as_slice).unwrap_or_default();
            (e.id.clone(), stays(world, e, trips))
        })
        .collect();
    let (plan, unreached, _) = attach(&stays_by, &freight.jobs);
    Merged { plan, unreached }
}

// ---------------------------------------------------------------------------
// Projections
// ---------------------------------------------------------------------------

/// The cars and orders at the end of one hour, according to Freight's own jobs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct ProjectedState {
    /// The hour this state ends.
    pub hour: u8,
    /// All cars: in a yard, or coupled to an engine.
    pub cars: Vec<Car>,
    /// Orders with their delivery so far.
    pub orders: Vec<OrderState>,
}

/// Why a job of Freight cannot be done, according to Freight's own notes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JobProblem {
    /// The op's precondition fails at that point of Freight's own plan.
    Impossible {
        /// The failed precondition.
        reason: FailReason,
    },
    /// Freight's other jobs leave the engine no time to be at this station then.
    Elsewhere,
}

/// A job that does not work in Freight's own projection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct JobWarning {
    /// Index of the job in Freight's notes.
    pub job: usize,
    /// What is wrong with it.
    pub problem: JobProblem,
}

/// The hour from which an engine's work at a station is finished.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct ReadyFlag {
    /// The engine.
    pub engine: EngineId,
    /// The station.
    pub station: StationId,
    /// The hour its last job there is done; the engine may leave from then on.
    pub hour: u8,
}

/// What Freight can read off its own jobs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct FreightProjection {
    /// The state before any job.
    pub start: ProjectedState,
    /// The state at the end of each hour from the start hour to the horizon.
    pub hours: Vec<ProjectedState>,
    /// Jobs that do not work.
    pub warnings: Vec<JobWarning>,
    /// When each engine's work at each station is finished.
    pub ready: Vec<ReadyFlag>,
}

/// Hours an op takes at a station.
fn op_hours(network: &Network, station: &str, op: &Op) -> u8 {
    match op {
        Op::Load { .. } => network.load_hours,
        Op::Process { .. } => network.station(station).and_then(|s| s.factory).map_or(0, |f| f.hours),
        Op::Deliver { .. } => network.deliver_hours,
        Op::Couple { .. } | Op::Uncouple { .. } => 0,
    }
}

/// Freight's own jobs played out in a world of its own assumptions.
///
/// Every pair of stations is one hour apart, nothing is closed, and engines
/// pull up to nine cars: Freight knows none of Routing's facts, and the
/// projection must not teach them. Each engine is taken to stand wherever its
/// jobs need it, one hour before the next job elsewhere.
pub fn freight_projection(world: &World, freight: &FreightNotes) -> FreightProjection {
    let net = &world.network;
    let start = world.start_hour();
    let mut edges = Vec::new();
    for (i, a) in net.stations.iter().enumerate() {
        for b in &net.stations[i + 1..] {
            edges.push(crate::world::Edge { a: a.id.clone(), b: b.id.clone(), hours: ASSUMED_TRIP_HOURS });
        }
    }
    let assumed = World {
        network: Network { edges, ..net.clone() },
        state: crate::world::WorldSnapshot {
            engines: world
                .state
                .engines
                .iter()
                .map(|e| EngineState { capacity: ASSUMED_CAPACITY, available_from: start, failed: false, ..e.clone() })
                .collect(),
            ..world.state.clone()
        },
        restrictions: vec![],
    };

    // One stay per run of consecutive jobs at the same station, entered one hour
    // before the first of them.
    let mut stays_by: BTreeMap<EngineId, Vec<Stay>> = BTreeMap::new();
    for e in &assumed.state.engines {
        let mut jobs: Vec<&Job> = freight.jobs.iter().filter(|j| j.engine == e.id).collect();
        jobs.sort_by_key(|j| j.hour);
        let mut list = vec![Stay { station: e.station.clone(), arrive: e.arrived_at.max(start), depart: None }];
        for job in jobs {
            if list.last().is_some_and(|s| s.station != job.station) {
                let leave = job.hour.saturating_sub(ASSUMED_TRIP_HOURS);
                list.last_mut().expect("nonempty").depart = Some(leave);
                list.push(Stay { station: job.station.clone(), arrive: job.hour, depart: None });
            }
        }
        stays_by.insert(e.id.clone(), list);
    }
    let (plan, unreached, origins) = attach(&stays_by, &freight.jobs);
    let (trace, states) = simulate_hourly(&assumed, &plan, &unreached);

    let mut warnings = Vec::new();
    for event in &trace.events {
        match &event.kind {
            EventKind::OpAbandoned { engine, stop, index, reason, .. } => {
                if let Some(&job) = origins.get(&(engine.clone(), *stop, *index)) {
                    warnings.push(JobWarning { job, problem: JobProblem::Impossible { reason: reason.clone() } });
                }
            }
            EventKind::OpUnreached { index, .. } => warnings.push(JobWarning { job: *index, problem: JobProblem::Elsewhere }),
            _ => {}
        }
    }
    warnings.sort_by_key(|w| w.job);

    let mut ready: BTreeMap<(EngineId, StationId), u8> = BTreeMap::new();
    for job in &freight.jobs {
        let done = job.hour.saturating_add(op_hours(net, &job.station, &job.op));
        let slot = ready.entry((job.engine.clone(), job.station.clone())).or_insert(done);
        *slot = (*slot).max(done);
    }
    let ready = ready.into_iter().map(|((engine, station), hour)| ReadyFlag { engine, station, hour }).collect();

    let project = |hour: u8, s: &crate::world::WorldSnapshot| ProjectedState { hour, cars: s.cars.clone(), orders: s.orders.clone() };
    let mut hours: Vec<ProjectedState> = states.iter().map(|s| project(s.hour, s)).collect();
    let last = hours.last().cloned().unwrap_or_else(|| project(start, &world.state));
    for hour in (hours.last().map_or(start, |s| s.hour + 1))..=net.horizon {
        hours.push(ProjectedState { hour, ..last.clone() });
    }
    FreightProjection { start: project(start, &world.state), hours, warnings, ready }
}

/// A problem Routing can see in its own trips.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TripProblem {
    /// The trip enters a track while it is closed.
    Closed {
        /// The hour the track opens again.
        until: u8,
    },
    /// Another trip of Routing's own plan is on the same track then.
    SharesTrack {
        /// The other engine.
        engine: EngineId,
        /// The hour that train leaves the track.
        until: u8,
    },
}

/// A trip with a problem Routing can know of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct TripWarning {
    /// The engine.
    pub engine: EngineId,
    /// Zero-based trip index.
    pub trip: usize,
    /// What is wrong.
    pub problem: TripProblem,
}

/// What Routing can read off its own trips.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, GameValue)]
pub struct RoutingProjection {
    /// Each engine's stays: where it is, and from which hour to which.
    pub engines: BTreeMap<EngineId, Vec<Stay>>,
    /// Trips that enter a closed track or share a track with another trip.
    pub warnings: Vec<TripWarning>,
}

/// Routing's trips as stays and the conflicts Routing's own facts reveal.
pub fn routing_projection(world: &World, routing: &RoutingNotes) -> RoutingProjection {
    let mut engines = BTreeMap::new();
    let mut legs: Vec<(EngineId, usize, StationId, StationId, u8, u8)> = Vec::new();
    for e in &world.state.engines {
        let trips = routing.engines.get(&e.id).map(Vec::as_slice).unwrap_or_default();
        let list = stays(world, e, trips);
        for (i, pair) in list.windows(2).enumerate() {
            legs.push((e.id.clone(), i, pair[0].station.clone(), pair[1].station.clone(), pair[0].depart.unwrap_or(0), pair[1].arrive));
        }
        engines.insert(e.id.clone(), list);
    }
    let mut warnings = Vec::new();
    for (i, (engine, trip, a, b, depart, _)) in legs.iter().enumerate() {
        if let Some(r) = world.restrictions.iter().find(|r| {
            ((r.a == *a && r.b == *b) || (r.a == *b && r.b == *a)) && r.from_hour <= *depart && *depart < r.until_hour
        }) {
            warnings.push(TripWarning { engine: engine.clone(), trip: *trip, problem: TripProblem::Closed { until: r.until_hour } });
        }
        for (j, (other, _, oa, ob, od, oarrive)) in legs.iter().enumerate() {
            let same = (oa == a && ob == b) || (oa == b && ob == a);
            let overlap = *depart < *oarrive && *od < legs[i].5;
            if j != i && same && overlap && (od, other) < (depart, engine) {
                warnings.push(TripWarning {
                    engine: engine.clone(),
                    trip: *trip,
                    problem: TripProblem::SharesTrack { engine: other.clone(), until: *oarrive },
                });
            }
        }
    }
    RoutingProjection { engines, warnings }
}
