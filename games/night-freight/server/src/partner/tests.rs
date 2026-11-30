//! Tests of the scripted Routing partner: reading speech, facts, goals and the
//! phase steps. Views come from the real game (seat A is Freight, seat B is
//! Routing), so the partner sees exactly what the host would send it.

use super::language::{extract_engines, extract_stations, extract_time, normalize};
use super::*;
use crate::notes::NoteEdit;
use crate::plan::{LoadFilter, Op};
use crate::scenario::builtin;
use crate::world::{CarKind, Commodity};
use crate::{Config, NightFreight};
use parlando_game_sdk::{Game, Role};

/// A session of one scenario with Freight in seat A.
fn game(scenario: &str) -> NightFreight {
    let config = Config { scenarios: Some(vec![scenario.into()]), freight_seat: None, max_runs: None };
    NightFreight::init(config, 1).unwrap()
}

/// Applies an action of a seat that must be accepted.
fn act(g: &mut NightFreight, who: Role, action: Action) {
    g.step(who, action).unwrap_or_else(|r| panic!("rejected: {}", r.code()));
}

/// Routing writes a trip.
fn add_trip(g: &mut NightFreight, engine: &str, depart: u8, to: &str) {
    act(g, Role::B, Action::Edit { edit: NoteEdit::AddTrip { engine: engine.into(), depart, to: to.into() } });
}

/// Freight writes a job.
fn add_job(g: &mut NightFreight, engine: &str, station: &str, hour: u8, op: Op) {
    act(g, Role::A, Action::Edit { edit: NoteEdit::AddJob { engine: engine.into(), station: station.into(), hour, op } });
}

/// A started partner on Routing's view of `g`, with the greeting already spoken.
fn partner(g: &NightFreight) -> Partner {
    let mut p = Partner::new();
    p.start(g.view_b());
    drain(&mut p);
    p
}

/// Collects what the partner says and sends until it has nothing more.
fn drain(p: &mut Partner) -> (String, Vec<Action>) {
    let (mut spoken, mut actions) = (Vec::new(), Vec::new());
    for _ in 0..30 {
        let r = p.respond(RespondReason::AfterObservation);
        spoken.extend(r.message.clone());
        actions.extend(r.action.clone());
        if r.message.is_none() && r.action.is_none() {
            break;
        }
    }
    (spoken.join(" "), actions)
}

/// One human utterance, then everything the partner answers.
fn says(p: &mut Partner, text: &str) -> (String, Vec<Action>) {
    p.hear(text);
    drain(p)
}

/// Compact text of edit actions for assertions.
fn edits(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .map(|a| match a {
            Action::Edit { edit: NoteEdit::AddTrip { engine, depart, to } } => format!("trip {engine} {depart} {to}"),
            Action::Edit { edit: NoteEdit::SetTripDepart { engine, index, depart } } => format!("depart {engine} {index} {depart}"),
            Action::Edit { edit: NoteEdit::TruncateTrips { engine, from } } => format!("truncate {engine} {from}"),
            Action::SetReady { ready } => format!("ready {ready}"),
            other => format!("{other:?}"),
        })
        .collect()
}

// -- understanding speech ---------------------------------------------------------------

#[test]
fn times_in_every_spoken_form() {
    let cases = [
        ("at fourteen hundred", 14), ("by two pm", 14), ("at oh six hundred", 6), ("at zero six hundred", 6),
        ("by 14:00", 14), ("at 1400", 14), ("at six o'clock", 6), ("at 6", 6), ("by twelve am", 0),
        ("at noon", 12), ("by midnight", 24), ("around twenty two", 22), ("after 7", 7), ("at 2pm", 14),
    ];
    for (said, hour) in cases {
        let (time, _) = extract_time(&normalize(said));
        assert_eq!(time.map(|t| t.hour), Some(hour), "{said}");
    }
}

#[test]
fn a_time_keeps_its_preposition_and_minutes_are_flagged() {
    let (time, rest) = extract_time(&normalize("get it there by 14:00 please"));
    let time = time.unwrap();
    assert_eq!((time.hour, time.prep.as_deref(), time.whole), (14, Some("by"), true));
    assert_eq!(rest, "get it there # please");
    assert!(!extract_time(&normalize("at 14:30")).0.unwrap().whole);
}

#[test]
fn durations_are_not_times() {
    assert_eq!(extract_time(&normalize("it takes 2 hours")).0, None);
    assert_eq!(extract_time(&normalize("pull 3 cars")).0, None);
}

#[test]
fn engines_and_stations_survive_transcription_slips() {
    let known = vec!["E1".to_string(), "E2".to_string()];
    let names: Vec<(String, String)> = ["avon", "bath", "corning", "dansville", "elmira"].iter().map(|s| (s.to_string(), s.to_string())).collect();
    let (engines, rest) = extract_engines(&normalize("send engine one to dans ville"), &known);
    assert_eq!(engines, ["E1"]);
    assert_eq!(extract_stations(&rest, &names), ["dansville"]);
    assert_eq!(extract_stations(&normalize("coring"), &names), ["corning"]);
    assert!(extract_stations(&normalize("good morning"), &names).is_empty());
    assert_eq!(extract_engines("e7 e2", &known).0, ["E2"], "unknown engines are ignored");
}

// -- facts --------------------------------------------------------------------------------

#[test]
fn greeting_and_facts() {
    let g = game("tutorial");
    let mut p = Partner::new();
    p.start(g.view_b());
    assert!(drain(&mut p).0.starts_with("I'm Routing."));
    assert!(says(&mut p, "how long from Corning to Dansville?").0.contains("1 hour"));
    assert!(says(&mut p, "how long is it from avon to corning").0.contains("4 hours, by way of Dansville"));
    assert!(says(&mut p, "how many cars can E1 pull").0.contains("E1 pulls up to 3 cars"));
    assert!(says(&mut p, "are any tracks closed?").0.contains("No track is closed"));
    assert!(says(&mut p, "where is E1").0.contains("E1 starts at Corning"));
}

#[test]
fn closed_tracks_are_listed_with_their_hours() {
    let g = game("bath-bananas");
    let mut p = partner(&g);
    assert_eq!(says(&mut p, "which tracks are closed").0, "Avon and Bath are closed from 05:00 until 09:00.");
}

#[test]
fn unrecognised_speech_is_answered_once_then_helped() {
    let mut p = partner(&game("tutorial"));
    assert_eq!(says(&mut p, "banana banana").0, "Sorry, I didn't catch that.");
    assert!(says(&mut p, "purple monkey").0.contains("You can ask"));
}

// -- goals -----------------------------------------------------------------------------------

#[test]
fn a_goal_is_committed_with_a_spoken_trip() {
    let mut p = partner(&game("tutorial"));
    let (spoken, actions) = says(&mut p, "I need an engine at Dansville by fourteen hundred");
    assert_eq!(edits(&actions), ["trip E1 0 dansville"]);
    assert!(spoken.contains("E1 leaves Corning at 00:00 and arrives at Dansville at 01:00."));
    assert!(spoken.contains("as early as the tracks allow"));
}

#[test]
fn the_engine_is_the_earliest_to_arrive_then_the_lowest_id() {
    let mut p = partner(&game("corning-juice"));
    let (_, actions) = says(&mut p, "bring an engine to Corning");
    assert_eq!(edits(&actions), ["trip E2 0 corning"], "2 h from Elmira; E1 needs 4; E2 before E3");
}

#[test]
fn a_refusal_names_the_earliest_alternative() {
    let mut p = partner(&game("corning-juice"));
    let (spoken, actions) = says(&mut p, "I need E2 at Avon by 3");
    assert!(actions.is_empty());
    assert_eq!(spoken, "No, E2 cannot be at Avon by 03:00. The earliest is E2, at 06:00.");
}

#[test]
fn a_question_does_not_commit_until_confirmed() {
    let mut p = partner(&game("corning-juice"));
    let (spoken, actions) = says(&mut p, "can E2 be at Dansville by 4?");
    assert!(actions.is_empty() && spoken.starts_with("Yes, E2 can be at Dansville at 03:00."), "{spoken}");
    let (_, actions) = says(&mut p, "yes do it");
    assert_eq!(edits(&actions), ["trip E2 0 corning", "trip E2 2 dansville"]);
}

#[test]
fn several_stops_in_one_sentence() {
    let mut p = partner(&game("corning-juice"));
    let (_, actions) = says(&mut p, "E1 to Dansville then Corning by 9");
    assert_eq!(edits(&actions), ["trip E1 0 dansville", "trip E1 3 corning"]);
}

#[test]
fn a_refused_part_of_a_sentence_commits_nothing() {
    let mut p = partner(&game("corning-juice"));
    let (spoken, actions) = says(&mut p, "E1 to Dansville then Corning by 3");
    assert!(actions.is_empty() && spoken.starts_with("No, E1 cannot be at Corning by 03:00"), "{spoken}");
}

#[test]
fn a_closed_track_delays_the_departure() {
    // Bath-Avon is closed from 05:00 to 09:00; E1 at Bath may not leave before 05:00.
    let mut p = partner(&game("bath-bananas"));
    let (spoken, actions) = says(&mut p, "E1 to Avon after 5");
    assert_eq!(edits(&actions), ["trip E1 9 avon"]);
    assert!(spoken.contains("leaves Bath at 09:00 and arrives at Avon at 13:00"), "{spoken}");
    assert!(spoken.contains("closed until 09:00"), "{spoken}");
}

#[test]
fn a_train_on_the_track_delays_the_other_train() {
    let mut g = game("corning-juice");
    add_trip(&mut g, "E1", 5, "dansville"); // Avon-Dansville is occupied from 05:00 to 08:00
    let mut p = partner(&g);
    let (spoken, actions) = says(&mut p, "E2 to Avon");
    assert_eq!(edits(&actions), ["trip E2 0 corning", "trip E2 2 dansville", "trip E2 8 avon"]);
    assert!(spoken.contains("E1 is on the track until 08:00"), "{spoken}");
}

#[test]
fn a_cargo_ready_hour_moves_the_departure_of_that_stop() {
    let mut g = game("tutorial");
    add_trip(&mut g, "E1", 0, "dansville");
    let mut p = partner(&g);
    let (spoken, actions) = says(&mut p, "E1 can leave Corning at 7");
    assert_eq!(edits(&actions), ["depart E1 0 7"]);
    assert_eq!(spoken, "E1 leaves Corning at 07:00.");
}

#[test]
fn a_cargo_ready_hour_is_remembered_for_the_next_trip() {
    let mut p = partner(&game("tutorial"));
    let (spoken, actions) = says(&mut p, "the cargo is ready at 7");
    assert!(actions.is_empty() && spoken.starts_with("Noted: E1 can leave Corning at 07:00."), "{spoken}");
    let (spoken, actions) = says(&mut p, "E1 to Dansville");
    assert_eq!(edits(&actions), ["trip E1 7 dansville"]);
    assert!(spoken.contains("leaves Corning at 07:00 and arrives at Dansville at 08:00"), "{spoken}");
}

#[test]
fn an_engine_already_there_is_not_moved() {
    let mut p = partner(&game("tutorial"));
    let (spoken, actions) = says(&mut p, "I need E1 at Corning by 3");
    assert!(actions.is_empty() && spoken.contains("already at Corning at 00:00"), "{spoken}");
}

#[test]
fn clear_and_undo() {
    let mut g = game("tutorial");
    add_trip(&mut g, "E1", 0, "dansville");
    let mut p = partner(&g);
    let (spoken, actions) = says(&mut p, "clear E1");
    assert_eq!((edits(&actions), spoken.as_str()), (vec!["truncate E1 0".to_string()], "Cleared E1."));

    let mut p = partner(&game("tutorial"));
    says(&mut p, "E1 to Dansville");
    let (spoken, actions) = says(&mut p, "undo");
    assert_eq!(edits(&actions), ["truncate E1 0"]);
    assert!(spoken.starts_with("Undone"));
    assert_eq!(says(&mut p, "undo").0, "There is nothing to undo.");
}

// -- control and phases ---------------------------------------------------------------------

#[test]
fn ready_and_wait_are_told_apart_from_cargo_ready() {
    let mut p = partner(&game("tutorial"));
    assert_eq!(edits(&says(&mut p, "okay I'm ready").1), ["ready true"]);
    assert_eq!(edits(&says(&mut p, "wait, hold on").1), ["ready false"]);
    // With an hour in it, "ready" is about the engine's departure, not about running the plan.
    assert!(says(&mut p, "the cargo is ready at 7").1.is_empty());
}

#[test]
fn replay_and_continue_are_sent_automatically_and_a_rejection_is_reported() {
    let sc = builtin("tutorial").unwrap();
    let mut g = game("tutorial");
    for j in &sc.reference_plan.freight.jobs {
        add_job(&mut g, &j.engine, &j.station, j.hour, j.op.clone());
    }
    for (engine, trips) in &sc.reference_plan.routing.engines {
        for t in trips {
            add_trip(&mut g, engine, t.depart, &t.to);
        }
    }
    let mut p = partner(&g);
    act(&mut g, Role::A, Action::SetReady { ready: true });
    act(&mut g, Role::B, Action::SetReady { ready: true });
    p.view = Some(g.view_b());
    assert!(matches!(p.respond(RespondReason::AfterObservation).action, Some(Action::ReplayFinished)));
    act(&mut g, Role::A, Action::ReplayFinished);
    act(&mut g, Role::B, Action::ReplayFinished);
    p.view = Some(g.view_b());
    assert!(matches!(p.respond(RespondReason::AfterObservation).action, Some(Action::Continue)));

    let mut p = partner(&game("tutorial"));
    let message = p.respond(RespondReason::ActionRejected("not_adjacent".into())).message.unwrap();
    assert!(message.contains("not_adjacent"));
}

#[test]
fn the_partner_stays_silent_as_freight() {
    let g = game("tutorial");
    let mut p = Partner::new();
    p.start(g.view_a());
    assert_eq!(drain(&mut p), (String::new(), vec![]));
    assert_eq!(says(&mut p, "hello"), (String::new(), vec![]));
}

/// Plays the tutorial with Freight's reference jobs and `trips` for Routing, then
/// returns to planning with the failed run in view.
fn failed_run(trips: &[(u8, &str)], jobs: &[(u8, &str, Op)]) -> NightFreight {
    let mut g = game("tutorial");
    for (hour, station, op) in jobs {
        add_job(&mut g, "E1", station, *hour, op.clone());
    }
    for (depart, to) in trips {
        add_trip(&mut g, "E1", *depart, to);
    }
    act(&mut g, Role::A, Action::SetReady { ready: true });
    act(&mut g, Role::B, Action::SetReady { ready: true });
    act(&mut g, Role::A, Action::ReplayFinished);
    act(&mut g, Role::B, Action::ReplayFinished);
    g
}

fn couple() -> Op {
    Op::Couple { kind: CarKind::Boxcar, load: LoadFilter::Any, count: 1 }
}

fn load() -> Op {
    Op::Load { commodity: Commodity::Oranges, count: 1 }
}

#[test]
fn a_failed_run_is_explained_from_the_shared_film() {
    // Routing leaves at 03:00, so Freight's delivery at 02:00 finds no engine at Dansville.
    let g = failed_run(&[(3, "dansville")], &[(0, "corning", couple()), (0, "corning", load()), (2, "dansville", Op::Deliver { order: "O1".into() })]);
    let mut p = partner(&g);
    let (spoken, _) = says(&mut p, "why did it fail?");
    assert!(spoken.contains("O1 was not delivered in time"), "{spoken}");
    assert!(spoken.contains("A job of Freight's at Dansville at 02:00 found E1 elsewhere."), "{spoken}");
}

#[test]
fn a_departure_that_differed_from_the_notes_is_named() {
    // Routing planned to leave at 00:00, but loading kept the engine until 01:00.
    let g = failed_run(&[(0, "dansville")], &[(0, "corning", couple()), (0, "corning", load())]);
    let mut p = partner(&g);
    let (spoken, _) = says(&mut p, "what went wrong");
    assert!(spoken.contains("I planned E1 to leave Corning at 00:00, but it left at 01:00."), "{spoken}");
}
