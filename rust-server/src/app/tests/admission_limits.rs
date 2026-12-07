//! Room pairing by data purpose and the waiting-room and speech-recognition capacity limits.
//!
//! Admission has to keep test-run and research participants apart, and has to refuse new
//! rooms or seats once the configured capacity is used. Each scenario states the refusal the
//! server must give and a control that shows the same flow succeeding when the limit is not
//! reached, so that a refusal cannot be mistaken for an unrelated failure.

use super::*;

/// Moves the experiment through `inactive` to another intake state.
async fn set_status(router: &TestRouter, status: &str) {
    for step in ["inactive", status] {
        let (code, body) = admin_json_request(
            router.clone(),
            http::Method::POST,
            "/api/admin/experiment/status",
            json!({"status": step}),
        )
        .await;
        assert_eq!(code, StatusCode::OK, "{step}: {body}");
    }
}

/// Registers a participant, records consent and asks for a seat.
async fn request_seat(router: &TestRouter) -> (StatusCode, Value) {
    let id = create_direct_participant(router.clone(), "Player").await;
    consent_participant(router.clone(), &id).await;
    participant_json_request(
        router.clone(),
        &id,
        http::Method::POST,
        "/api/sessions",
        json!({}),
    )
    .await
}

/// Returns the room that a successful seat request placed the participant in.
fn room_of(response: &Value) -> &str {
    response["participant_state"]["public_session_id"]
        .as_str()
        .unwrap_or_else(|| panic!("no room in {response}"))
}

/// A test-run participant never pairs with a research participant.
#[tokio::test]
async fn testing_and_research_participants_never_share_a_room() {
    let router = build_router(live_game(), step_five_config(), ServeOptions::default())
        .await
        .unwrap();
    set_status(&router, "testing").await;
    let (status, tester) = request_seat(&router).await;
    assert_eq!(status, StatusCode::OK, "{tester}");
    assert_eq!(tester["participant_state"]["role"], "A");

    // The test-run room is still waiting for a partner, yet a research participant must not
    // take its second seat.
    set_status(&router, "active").await;
    let (status, researcher) = request_seat(&router).await;
    assert_eq!(status, StatusCode::OK, "{researcher}");
    assert_ne!(room_of(&researcher), room_of(&tester));
    assert_eq!(researcher["participant_state"]["role"], "A");

    // Control: a second research participant does pair with the waiting research room.
    let (status, partner) = request_seat(&router).await;
    assert_eq!(status, StatusCode::OK, "{partner}");
    assert_eq!(room_of(&partner), room_of(&researcher));
    assert_eq!(partner["participant_state"]["role"], "B");
}

/// A second waiting room is refused once the waiting capacity is full.
#[tokio::test]
async fn waiting_capacity_refuses_an_additional_room() {
    let mut config = step_five_config();
    config.capacity.max_waiting_sessions = 1;
    let router = build_router(live_game(), config, ServeOptions::default())
        .await
        .unwrap();
    // A research participant cannot join the lone test-run room, so it needs a room of its own.
    set_status(&router, "testing").await;
    let (status, tester) = request_seat(&router).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "control: the first waiting room fits: {tester}"
    );

    set_status(&router, "active").await;
    let (status, refused) = request_seat(&router).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{refused}");
    assert_eq!(
        refused["raw"],
        "Waiting-session capacity is temporarily full"
    );
}

/// With one recognition stream allowed, a second human seat is refused.
#[tokio::test]
async fn transcription_capacity_refuses_an_additional_seat() {
    let mut config = voice_enabled_config();
    config.transcription.enabled = true;
    config.speechmatics.api_key = "test-key".to_string();
    config.capacity.max_transcription_streams = 1;
    let router = build_router(live_game(), config, ServeOptions::default())
        .await
        .unwrap();

    let (status, first) = request_seat(&router).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "control: the first stream fits: {first}"
    );
    let (status, refused) = request_seat(&router).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{refused}");
    assert_eq!(refused["raw"], "Transcription capacity is temporarily full");
}
