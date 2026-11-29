//! Live delivery of accepted actions under the observations contract: each role is told only
//! what the game shows it, the submitter alone sees its `submission_id`, and the research
//! log and replay record exactly who was notified.

use super::*;

/// Opens both sockets of a fresh human-versus-human room and waits until both are active.
async fn active_pair(
    router: &TestRouter,
) -> (
    String,
    tokio::task::JoinHandle<()>,
    impl futures_util::Stream<
            Item = Result<TungsteniteMessage, tokio_tungstenite::tungstenite::Error>,
        > + futures_util::Sink<TungsteniteMessage, Error = tokio_tungstenite::tungstenite::Error>
        + Unpin,
    impl futures_util::Stream<
            Item = Result<TungsteniteMessage, tokio_tungstenite::tungstenite::Error>,
        > + futures_util::Sink<TungsteniteMessage, Error = tokio_tungstenite::tungstenite::Error>
        + Unpin,
) {
    let (a, b, room) = create_joined_room(router.clone()).await;
    let (base, server) = spawn_test_server(router.clone()).await;
    let (mut first, _) = connect_async(game_socket_url(router, &base, &room, &a).await)
        .await
        .unwrap();
    let (mut second, _) = connect_async(game_socket_url(router, &base, &room, &b).await)
        .await
        .unwrap();
    read_participant_state(&mut first, "active").await;
    read_participant_state(&mut second, "active").await;
    (room, server, first, second)
}

/// Returns the recorded `game_action_accepted` payloads in order.
async fn accepted_payloads(router: &TestRouter) -> Vec<Value> {
    let (status, export) = admin_json_request(
        router.clone(),
        http::Method::GET,
        "/api/admin/export?variant=full",
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    export["session_events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|event| event["event_type"] == "game_action_accepted")
        .map(|event| event["payload"].clone())
        .collect()
}

/// A private action is acknowledged to its actor alone, and the partner hears nothing.
#[tokio::test]
async fn private_action_is_acknowledged_to_the_actor_only() {
    let router = build_router(live_game(), step_five_config(), ServeOptions::default())
        .await
        .unwrap();
    let (_room, server, mut a, mut b) = active_pair(&router).await;
    send_ws_json(
        &mut a,
        json!({"type":"action","action":{"private":true},"submission_id":41}),
    )
    .await;
    let transition = read_ws_type(&mut a, "transition").await;
    assert_eq!(transition["submission_id"], 41);
    assert!(transition.get("observation").is_none());
    assert_eq!(transition["view"]["role"], "A");
    assert_no_ws_type(&mut b, "transition").await;

    let accepted = accepted_payloads(&router).await;
    assert_eq!(accepted.len(), 1);
    assert_eq!(accepted[0]["action"], json!({"private": true}));
    assert_eq!(accepted[0]["notified"], json!(["A"]));
    assert_eq!(accepted[0]["observations"], json!({}));
    server.abort();
}

/// A signal reaches the partner as an observation without an ID or any action.
#[tokio::test]
async fn signal_is_observed_by_the_partner_without_the_action() {
    let router = build_router(live_game(), step_five_config(), ServeOptions::default())
        .await
        .unwrap();
    let (_room, server, mut a, mut b) = active_pair(&router).await;
    send_ws_json(
        &mut a,
        json!({"type":"action","action":{"signal":"hi"},"submission_id":5}),
    )
    .await;
    let own = read_ws_type(&mut a, "transition").await;
    assert_eq!(own["submission_id"], 5);
    assert!(own.get("observation").is_none());

    let partner = read_ws_type(&mut b, "transition").await;
    assert_eq!(partner["observation"], "hi");
    assert!(partner["submission_id"].is_null());
    assert_eq!(partner["view"]["role"], "B");
    assert!(partner.get("action").is_none() && partner.get("actor").is_none());

    let accepted = accepted_payloads(&router).await;
    assert_eq!(accepted[0]["observations"], json!({"B": "hi"}));
    assert_eq!(accepted[0]["notified"], json!(["A", "B"]));
    server.abort();
}

/// A rejected action is reported with its ID to the submitter only and leaves no accepted event.
#[tokio::test]
async fn rejected_action_reaches_only_the_submitter_with_its_id() {
    let router = build_router(live_game(), step_five_config(), ServeOptions::default())
        .await
        .unwrap();
    let (_room, server, mut a, mut b) = active_pair(&router).await;
    send_ws_json(
        &mut a,
        json!({"type":"action","action":{"invalid":true},"submission_id":12}),
    )
    .await;
    let rejected = read_ws_type(&mut a, "action_rejected").await;
    assert_eq!(rejected["code"], "invalid_tiny_action");
    assert_eq!(rejected["submission_id"], 12);
    assert_no_ws_type(&mut b, "action_rejected").await;
    assert_no_ws_type(&mut b, "transition").await;
    assert!(accepted_payloads(&router).await.is_empty());
    server.abort();
}

/// An action that cannot be decoded is rejected with the same ID-bearing message.
#[tokio::test]
async fn undecodable_action_is_rejected_with_its_submission_id() {
    let router = build_router(live_game(), step_five_config(), ServeOptions::default())
        .await
        .unwrap();
    let (_room, server, mut a, mut b) = active_pair(&router).await;
    // Nesting beyond the wire depth limit (but within the JSON parser's) cannot become a component value.
    let mut nested = json!(0);
    for _ in 0..80 {
        nested = json!([nested]);
    }
    send_ws_json(
        &mut a,
        json!({"type":"action","action":nested,"submission_id":3}),
    )
    .await;
    let rejected = read_ws_type(&mut a, "action_rejected").await;
    assert_eq!(rejected["code"], "invalid_action");
    assert_eq!(rejected["submission_id"], 3);
    assert_no_ws_type(&mut b, "action_rejected").await;
    assert!(accepted_payloads(&router).await.is_empty());
    server.abort();
}

/// Replay shows each role only the transitions that role was notified of, with its observation.
#[tokio::test]
async fn replay_follows_what_each_role_was_notified_of() {
    let router = build_router(live_game(), step_five_config(), ServeOptions::default())
        .await
        .unwrap();
    let (_room, server, mut a, mut b) = active_pair(&router).await;
    send_ws_json(
        &mut a,
        json!({"type":"action","action":{"private":true},"submission_id":1}),
    )
    .await;
    read_ws_type(&mut a, "transition").await;
    send_ws_json(
        &mut a,
        json!({"type":"action","action":{"signal":"hi"},"submission_id":2}),
    )
    .await;
    read_ws_type(&mut a, "transition").await;
    read_ws_type(&mut b, "transition").await;

    let (_, list) = admin_json_request(
        router.clone(),
        http::Method::GET,
        "/api/admin/sessions",
        Value::Null,
    )
    .await;
    let id = list["sessions"][0]["session_id"].as_i64().unwrap();
    let (status, replay) = admin_json_request(
        router,
        http::Method::GET,
        &format!("/api/admin/sessions/{id}/replay"),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let frames_a = replay["roles"]["A"].as_array().unwrap();
    let frames_b = replay["roles"]["B"].as_array().unwrap();
    // A: initial frame, its private action, its signal. B: initial frame and the signal.
    assert_eq!(frames_a.len(), 3);
    assert_eq!(frames_b.len(), 2);
    assert_eq!(frames_a[1]["transition"], json!({}));
    assert_eq!(frames_a[2]["transition"], json!({}));
    assert_eq!(frames_b[1]["transition"], json!({"observation": "hi"}));
    assert_eq!(frames_b[1]["view"]["role"], "B");
    server.abort();
}

/// Records whether each delivered transition accepted the agent's own action.
struct OwnActionAgent {
    acted: bool,
    own: Arc<Mutex<Vec<bool>>>,
}

#[async_trait]
impl Agent for OwnActionAgent {
    /// Signals once, then waits for the human.
    async fn respond(&mut self) -> Result<Option<AgentResponse>> {
        if std::mem::replace(&mut self.acted, true) {
            return Ok(None);
        }
        Ok(Some(AgentResponse::action(ComponentValue::from_typed(
            &json!({"signal": "from-agent"}),
        )?)))
    }

    /// Records the own-action flag of each transition.
    async fn observe(&mut self, delivery: crate::agents::Delivery) -> Result<()> {
        self.own
            .lock()
            .unwrap()
            .push(delivery.transition.unwrap().own_action);
        Ok(())
    }
}

/// Creates [`OwnActionAgent`]s sharing one record.
struct OwnActionFactory(Arc<Mutex<Vec<bool>>>);

#[async_trait]
impl AgentFactory for OwnActionFactory {
    /// Uses the shared test definition.
    fn definition(&self) -> AgentDefinition {
        test_agent_definition()
    }

    /// Creates an agent that has not yet acted.
    async fn create(&self, _context: AgentContext) -> Result<Box<dyn Agent + Send>> {
        Ok(Box::new(OwnActionAgent {
            acted: false,
            own: self.0.clone(),
        }))
    }

    /// Uses the shared test identity.
    fn identity(&self, _settings: &Value) -> Result<AgentIdentity> {
        test_agent_identity()
    }
}

/// The agent's notice is flagged as its own action exactly when it accepted that agent's action.
#[tokio::test]
async fn live_agent_notices_flag_only_its_own_actions() {
    let own = Arc::new(Mutex::new(Vec::new()));
    let router = build_router(
        live_game(),
        human_vs_agent_config(),
        ServeOptions {
            agent_factory: Some(Arc::new(OwnActionFactory(own.clone()))),
            ..ServeOptions::default()
        },
    )
    .await
    .unwrap();
    let (human, room) = create_human_vs_agent_room(router.clone(), "Human").await;
    let (base, server) = spawn_test_server(router.clone()).await;
    let (mut socket, _) = connect_async(game_socket_url(&router, &base, &room, &human).await)
        .await
        .unwrap();
    read_participant_state(&mut socket, "active").await;
    let heard = read_ws_type(&mut socket, "transition").await;
    assert_eq!(heard["observation"], "from-agent");
    send_ws_json(
        &mut socket,
        json!({"type":"action","action":{"signal":"from-human"},"submission_id":1}),
    )
    .await;
    read_ws_type(&mut socket, "transition").await;
    for _ in 0..40 {
        if own.lock().unwrap().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(*own.lock().unwrap(), [true, false]);
    server.abort();
}
