//! Notes: edit validation, compilation of trips and jobs into the executable
//! plan, and the two projections, on the laboratory world (cycle a-b-c, spur
//! c-d, every trip one hour; engines E1 at a and E2 at b, capacity 2).

mod common;

use common::*;
use parlando_night_freight::notes::{
    apply_edit, compile, empty_notes, freight_projection, routing_projection, EditContext, FreightNotes, Job, JobProblem,
    JointNotes, NoteEdit, RoutingNotes, Trip, TripProblem, MAX_JOBS, MAX_TRIPS,
};
use parlando_night_freight::plan::{Depart, LoadFilter, Op};
use parlando_night_freight::sim::{simulate, EventKind, FailReason};
use parlando_night_freight::world::{CarAt, CarKind, Commodity, Restriction};

fn trip(depart: u8, to: &str) -> Trip {
    Trip { depart, to: to.into() }
}

fn job(engine: &str, station: &str, hour: u8, op: Op) -> Job {
    Job { engine: engine.into(), station: station.into(), hour, op }
}

fn routing(trips: Vec<(&str, Vec<Trip>)>) -> RoutingNotes {
    RoutingNotes { engines: trips.into_iter().map(|(e, t)| (e.to_string(), t)).collect() }
}

fn couple(count: u8) -> Op {
    couple_boxcars(count)
}

/// Edits are applied one at a time with the context of a role.
fn apply(notes: &mut JointNotes, edit: NoteEdit, freight: bool) -> Result<(), &'static str> {
    let world = lab_world();
    let orders = freight.then(|| world.state.orders.iter().map(|o| o.id.as_str()).collect());
    apply_edit(notes, &edit, &EditContext { world: &world, orders })
}

/// Trips read as stays: where an engine is, from which hour to which.
#[test]
fn trips_become_stays() {
    let world = lab_world();
    let e1 = world.engine("E1").unwrap();
    let stays = parlando_night_freight::notes::stays(&world, e1, &[trip(2, "b"), trip(4, "c")]);
    let flat: Vec<_> = stays.iter().map(|s| (s.station.as_str(), s.arrive, s.depart)).collect();
    assert_eq!(flat, [("a", 0, Some(2)), ("b", 3, Some(4)), ("c", 5, None)]);
    // No trips: the engine stays where it is.
    let flat = parlando_night_freight::notes::stays(&world, e1, &[]);
    assert_eq!(flat.len(), 1);
    assert_eq!((flat[0].station.as_str(), flat[0].depart), ("a", None));
}

/// A job goes to the stop where its engine stands at its hour; the hour of
/// departure still counts, the hours before arrival do not.
#[test]
fn jobs_attach_to_the_stay_that_contains_their_hour() {
    let world = lab_world();
    let notes = FreightNotes {
        jobs: vec![
            job("E1", "a", 0, couple(1)),   // standing at a from 0 to 2
            job("E1", "a", 2, couple(1)),   // the hour of departure still counts
            job("E1", "b", 2, couple(1)),   // E1 is on its way until 3: no engine there
            job("E1", "b", 3, couple(1)),   // arrives at b at 3
            job("E1", "c", 9, couple(1)),   // the last stay has no end
            job("E1", "d", 9, couple(1)),   // never visited
        ],
    };
    let r = routing(vec![("E1", vec![trip(2, "b"), trip(4, "c")])]);
    let merged = compile(&world, &r, &notes);
    let stops = &merged.plan.engines["E1"];
    assert_eq!(stops.iter().map(|s| s.station.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
    assert_eq!((stops[0].ops.len(), stops[0].starts.clone()), (2, vec![0, 2]));
    assert_eq!(stops[1].starts, vec![3]);
    assert_eq!(stops[2].starts, vec![9]);
    assert_eq!(stops[0].depart, Depart::At { hour: 2 });
    assert_eq!(stops[2].depart, Depart::Immediately, "the last stop stays");
    let lost: Vec<_> = merged.unreached.iter().map(|u| (u.index, u.station.as_str(), u.hour)).collect();
    assert_eq!(lost, [(2, "b", 2), (5, "d", 9)]);
    // The run says so, once per lost job, at the start of the day.
    let t = simulate(&world, &merged.plan, &merged.unreached);
    assert_eq!(find(&t, |k| matches!(k, EventKind::OpUnreached { .. })).len(), 2);
}

/// A station visited twice has two stays; a job goes to the first one containing its hour.
#[test]
fn a_revisited_station_has_two_stays() {
    let world = lab_world();
    let r = routing(vec![("E1", vec![trip(1, "b"), trip(2, "c"), trip(3, "a")])]);
    let notes = FreightNotes { jobs: vec![job("E1", "a", 1, couple(1)), job("E1", "a", 6, couple(1))] };
    let merged = compile(&world, &r, &notes);
    let stops = &merged.plan.engines["E1"];
    assert_eq!(stops.len(), 4);
    assert_eq!((stops[0].ops.len(), stops[3].ops.len()), (1, 1));
    assert!(merged.unreached.is_empty());
}

/// An op never starts before its hour, even when it is possible earlier.
#[test]
fn a_job_waits_for_its_hour() {
    let world = lab_world();
    let r = routing(vec![]);
    let notes = FreightNotes { jobs: vec![job("E1", "a", 3, couple(1))] };
    let merged = compile(&world, &r, &notes);
    let t = simulate(&world, &merged.plan, &merged.unreached);
    let done = find(&t, |k| matches!(k, EventKind::OpDone { .. }));
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].hour, 3);
}

/// Routing's edits follow the track and the clock, with stable codes.
#[test]
fn trip_edits_are_validated() {
    let mut notes = empty_notes(&lab_world());
    let add = |depart, to: &str| NoteEdit::AddTrip { engine: "E1".into(), depart, to: to.into() };
    assert_eq!(apply(&mut notes, add(0, "d"), false), Err("not_adjacent"));
    assert_eq!(apply(&mut notes, add(0, "zz"), false), Err("unknown_station"));
    assert_eq!(apply(&mut notes, NoteEdit::AddTrip { engine: "E9".into(), depart: 0, to: "b".into() }, false), Err("unknown_engine"));
    assert_eq!(apply(&mut notes, add(25, "b"), false), Err("invalid_hour"));
    assert_eq!(apply(&mut notes, add(2, "b"), false), Ok(()));
    // E1 reaches b at 3.
    assert_eq!(apply(&mut notes, add(2, "c"), false), Err("before_arrival"));
    assert_eq!(apply(&mut notes, add(3, "c"), false), Ok(()));
    let set = |index, depart| NoteEdit::SetTripDepart { engine: "E1".into(), index, depart };
    assert_eq!(apply(&mut notes, set(0, 2), false), Err("no_change"));
    assert_eq!(apply(&mut notes, set(0, 3), false), Err("overlaps_next_trip"));
    assert_eq!(apply(&mut notes, set(5, 3), false), Err("index_out_of_range"));
    assert_eq!(apply(&mut notes, set(1, 7), false), Ok(()));
    assert_eq!(notes.routing.engines["E1"], vec![trip(2, "b"), trip(7, "c")]);
    assert_eq!(apply(&mut notes, NoteEdit::TruncateTrips { engine: "E1".into(), from: 1 }, false), Ok(()));
    assert_eq!(notes.routing.engines["E1"], vec![trip(2, "b")]);
    // A rejected edit leaves the notes untouched.
    let before = notes.clone();
    assert!(apply(&mut notes, add(0, "a"), false).is_err());
    assert_eq!(notes, before);
}

/// The size limits hold.
#[test]
fn limits() {
    let mut notes = empty_notes(&lab_world());
    for i in 0..MAX_TRIPS {
        let to = if i % 2 == 0 { "b" } else { "a" };
        let edit = NoteEdit::AddTrip { engine: "E1".into(), depart: (2 * i) as u8, to: to.into() };
        assert_eq!(apply(&mut notes, edit, false), Ok(()), "trip {i}");
    }
    let edit = NoteEdit::AddTrip { engine: "E1".into(), depart: 24, to: "b".into() };
    assert_eq!(apply(&mut notes, edit, false), Err("too_many_trips"));
    for _ in 0..MAX_JOBS {
        let edit = NoteEdit::AddJob { engine: "E1".into(), station: "a".into(), hour: 1, op: couple(1) };
        assert_eq!(apply(&mut notes, edit, true), Ok(()));
    }
    let edit = NoteEdit::AddJob { engine: "E1".into(), station: "a".into(), hour: 1, op: couple(1) };
    assert_eq!(apply(&mut notes, edit, true), Err("too_many_jobs"));
}

/// What Freight can read off its jobs: where the cars are, hour by hour, the
/// hour an engine's work is finished, and which jobs cannot work.
#[test]
fn freight_projection_follows_cars_and_flags_problems() {
    let world = lab_world();
    let notes = FreightNotes {
        jobs: vec![
            job("E1", "a", 0, couple(2)),
            job("E1", "a", 0, load_bananas(1)),
            job("E1", "a", 1, Op::Load { commodity: Commodity::Oranges, count: 1 }), // a stocks no oranges
        ],
    };
    let p = freight_projection(&world, &notes);
    assert_eq!(p.start.hour, 0);
    assert_eq!(p.hours.len(), 25);
    // The two boxcars are on E1 at the end of hour 0; the load started then takes an hour,
    // so one boxcar carries bananas from the end of hour 1 on.
    let coupled = |h: usize| p.hours[h].cars.iter().filter(|c| matches!(&c.at, CarAt::Coupled { engine } if engine == "E1")).count();
    let bananas = |h: usize| p.hours[h].cars.iter().filter(|c| c.load == Some(Commodity::Bananas)).count();
    assert_eq!((coupled(0), bananas(0)), (2, 0));
    assert_eq!((coupled(1), bananas(1)), (2, 1));
    // Warnings name the failed precondition of the job at fault, here the third.
    assert_eq!(p.warnings.len(), 1);
    assert_eq!(p.warnings[0].job, 2);
    assert!(matches!(&p.warnings[0].problem, JobProblem::Impossible { reason: FailReason::NoStockHere { commodity: Commodity::Oranges } }));
    // Loading takes an hour: E1's work at a is finished at 2 (the failed job counts by its hour).
    let flag = p.ready.iter().find(|r| r.engine == "E1" && r.station == "a").unwrap();
    assert_eq!(flag.hour, 2);
}

/// One engine cannot do jobs at two stations in the same hour.
#[test]
fn freight_projection_flags_an_engine_in_two_places() {
    let world = lab_world();
    let notes = FreightNotes { jobs: vec![job("E1", "a", 5, couple(1)), job("E1", "c", 5, couple(1))] };
    let p = freight_projection(&world, &notes);
    assert!(p.warnings.iter().any(|w| matches!(w.problem, JobProblem::Elsewhere)), "{:?}", p.warnings);
}

/// Freight's projection may use only what Freight knows: it is the same in
/// a world with other trip times, capacities and closures.
#[test]
fn freight_projection_does_not_depend_on_routings_facts() {
    let notes = FreightNotes {
        jobs: vec![
            job("E1", "a", 0, couple(2)),
            job("E1", "a", 0, load_bananas(1)),
            job("E1", "c", 4, Op::Deliver { order: "O1".into() }),
            job("E2", "b", 2, couple(2)),
        ],
    };
    let plain = freight_projection(&lab_world(), &notes);
    let mut other = lab_world();
    for e in &mut other.network.edges {
        e.hours += 2;
    }
    for e in &mut other.state.engines {
        e.capacity = 1;
        e.available_from = 5;
    }
    other.restrictions.push(Restriction { a: "a".into(), b: "c".into(), from_hour: 0, until_hour: 20 });
    assert_eq!(freight_projection(&other, &notes), plain);
}

/// What Routing can read off its trips: stays, and the conflicts its own facts reveal.
#[test]
fn routing_projection_shows_stays_and_conflicts() {
    let mut world = lab_world();
    world.restrictions.push(Restriction { a: "a".into(), b: "b".into(), from_hour: 0, until_hour: 5 });
    let r = routing(vec![("E1", vec![trip(2, "b")]), ("E2", vec![trip(2, "a")])]);
    let p = routing_projection(&world, &r);
    assert_eq!(p.engines["E1"].len(), 2);
    assert_eq!(p.engines["E1"][1].arrive, 3);
    // Both trips enter the closed track a-b, and they share it: the later-sorted one is flagged.
    let closed: Vec<_> = p.warnings.iter().filter(|w| matches!(w.problem, TripProblem::Closed { until: 5 })).map(|w| w.engine.as_str()).collect();
    assert_eq!(closed, ["E1", "E2"]);
    let shared: Vec<_> = p.warnings.iter().filter_map(|w| match &w.problem {
        TripProblem::SharesTrack { engine, until } => Some((w.engine.as_str(), engine.as_str(), *until)),
        _ => None,
    }).collect();
    assert_eq!(shared, [("E2", "E1", 3)]);
    // Without the closure and the other train there is nothing to report.
    let quiet = routing_projection(&lab_world(), &routing(vec![("E1", vec![trip(2, "b")])]));
    assert!(quiet.warnings.is_empty());
}

/// Unused helper types stay exercised: a deliver at the wrong place fails in the run, not in the editor.
#[test]
fn a_job_that_cannot_work_is_accepted_and_fails_in_the_run() {
    let world = lab_world();
    let mut notes = empty_notes(&world);
    let edit = NoteEdit::AddJob { engine: "E1".into(), station: "a".into(), hour: 0, op: Op::Couple { kind: CarKind::Tanker, load: LoadFilter::Any, count: 9 } };
    assert_eq!(apply(&mut notes, edit, true), Ok(()));
    let merged = compile(&world, &notes.routing, &notes.freight);
    let t = simulate(&world, &merged.plan, &merged.unreached);
    assert!(!find(&t, |k| matches!(k, EventKind::OpAbandoned { .. })).is_empty());
}
