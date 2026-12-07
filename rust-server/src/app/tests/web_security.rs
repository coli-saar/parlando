//! Browser-facing security checks on the administrator API, the WebSocket upgrades and
//! participant creation.
//!
//! Each test drives the real router (and, for WebSockets, a real local listener) with a
//! request that a correct server must refuse, next to a control request that differs only in
//! the property under test and must be accepted. Pairing the two keeps a test from passing
//! merely because every request is rejected for an unrelated reason. No browser is involved.

use super::*;
use tokio_tungstenite::tungstenite::{client::IntoClientRequest, Error as WsError};

use crate::auth::{ADMIN_ABSOLUTE_SECONDS, ADMIN_IDLE_SECONDS};
use crate::storage::{experiment_store_from_url, SharedExperimentStore, StoredAdminSession};

/// Cookie token of the session seeded by [`seed_session`].
const SEEDED_TOKEN: &str = "seeded-session-token";
/// Synchronizer token of the session seeded by [`seed_session`].
const SEEDED_CSRF: &str = "seeded-csrf-token";
/// Lifecycle route used as a representative state-changing administrator request.
const MUTATION_PATH: &str = "/api/admin/experiment/status";
/// Read-only administrator route used to observe whether a session is still accepted.
const READ_PATH: &str = "/api/admin/load";

/// Returns the current Unix time in seconds.
fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Starts a router on a SQLite file and returns a second handle on that same database.
///
/// The handle lets a test plant administrator sessions with chosen roles and ages, which no
/// public route can create: the built-in login always issues a fresh administrator session.
async fn router_with_store() -> (TestRouter, SharedExperimentStore, tempfile::TempDir) {
    let (config, temp) = sqlite_config();
    let url = config.database.url.clone();
    let router = build_router(live_game(), config, ServeOptions::default())
        .await
        .unwrap();
    let store = experiment_store_from_url(&url).await.unwrap();
    (router, store, temp)
}

/// Stores a session that the server will accept for [`SEEDED_TOKEN`].
///
/// Any earlier session for the token is replaced. The digest is the unkeyed SHA-256 of the token in unpadded URL-safe base64, which is how
/// the server looks sessions up; the token itself is never stored.
async fn seed_session(
    store: &SharedExperimentStore,
    role: &str,
    created_at: i64,
    last_seen_at: i64,
) {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use sha2::{Digest as _, Sha256};
    let token_digest = URL_SAFE_NO_PAD.encode(Sha256::digest(SEEDED_TOKEN.as_bytes()));
    store.delete_admin_session(&token_digest).await.unwrap();
    store
        .save_admin_session(StoredAdminSession {
            token_digest,
            role: role.to_string(),
            csrf_token: SEEDED_CSRF.to_string(),
            created_at,
            last_seen_at,
        })
        .await
        .unwrap();
}

/// Sends one request carrying the seeded session cookie plus the supplied extra headers.
async fn seeded_request(
    router: &TestRouter,
    method: http::Method,
    path: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(
            http::header::COOKIE,
            format!("parlando_admin={SEEDED_TOKEN}"),
        )
        .header(http::header::CONTENT_TYPE, "application/json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = router
        .oneshot(
            request
                .body(Body::from(json!({"status": "active"}).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8_lossy(&body).to_string())
}

/// A state-changing request needs the session's own CSRF token, not merely a valid cookie.
#[tokio::test]
async fn administrator_mutations_require_the_sessions_csrf_token() {
    let (router, store, _temp) = router_with_store().await;
    let now = now();
    seed_session(&store, "administrator", now, now).await;

    let (status, _) = seeded_request(
        &router,
        http::Method::POST,
        MUTATION_PATH,
        &[("x-csrf-token", SEEDED_CSRF)],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "control: the matching token works");

    let (missing, body) = seeded_request(&router, http::Method::POST, MUTATION_PATH, &[]).await;
    assert_eq!(missing, StatusCode::FORBIDDEN);
    assert!(body.contains("Invalid CSRF token"), "{body}");
    let (wrong, body) = seeded_request(
        &router,
        http::Method::POST,
        MUTATION_PATH,
        &[("x-csrf-token", "another-sessions-token")],
    )
    .await;
    assert_eq!(wrong, StatusCode::FORBIDDEN);
    assert!(body.contains("Invalid CSRF token"), "{body}");
}

/// A read-only operator may read but never change experiments.
#[tokio::test]
async fn operator_sessions_can_read_but_not_mutate() {
    let (router, store, _temp) = router_with_store().await;
    let now = now();
    seed_session(&store, "operator", now, now).await;
    let csrf = [("x-csrf-token", SEEDED_CSRF)];

    let (read, _) = seeded_request(&router, http::Method::GET, READ_PATH, &[]).await;
    assert_eq!(read, StatusCode::OK, "control: operators may read");
    let (mutate, body) = seeded_request(&router, http::Method::POST, MUTATION_PATH, &csrf).await;
    assert_eq!(mutate, StatusCode::FORBIDDEN);
    assert!(body.contains("Administrator role required"), "{body}");
    let (logout, _) = seeded_request(&router, http::Method::POST, "/api/admin/logout", &csrf).await;
    assert_eq!(logout, StatusCode::OK, "operators may still sign out");
}

/// Cross-site signals reject an otherwise valid administrator mutation.
#[tokio::test]
async fn administrator_mutations_reject_cross_site_requests() {
    let (router, store, _temp) = router_with_store().await;
    let now = now();
    seed_session(&store, "administrator", now, now).await;
    let csrf = ("x-csrf-token", SEEDED_CSRF);

    for (label, headers) in [
        ("same site", vec![csrf, ("sec-fetch-site", "same-origin")]),
        (
            "configured origin",
            vec![csrf, ("origin", "http://localhost:8000")],
        ),
    ] {
        let (status, body) =
            seeded_request(&router, http::Method::POST, MUTATION_PATH, &headers).await;
        assert_eq!(status, StatusCode::OK, "control {label}: {body}");
    }
    let (fetch_site, body) = seeded_request(
        &router,
        http::Method::POST,
        MUTATION_PATH,
        &[csrf, ("sec-fetch-site", "cross-site")],
    )
    .await;
    assert_eq!(fetch_site, StatusCode::FORBIDDEN);
    assert!(body.contains("Cross-site"), "{body}");
    let (origin, body) = seeded_request(
        &router,
        http::Method::POST,
        MUTATION_PATH,
        &[csrf, ("origin", "https://evil.example")],
    )
    .await;
    assert_eq!(origin, StatusCode::FORBIDDEN);
    assert!(body.contains("origin is not allowed"), "{body}");
}

/// Off loopback, an administrator mutation must name an allowed Origin.
#[tokio::test]
async fn public_deployments_require_an_origin_on_administrator_mutations() {
    let (mut config, _temp) = sqlite_config();
    config.server.public_base_url = "https://experiments.example.edu".to_string();
    let url = config.database.url.clone();
    let router = TestRouter::new(
        crate::app::build_router(live_game(), config, ServeOptions::default())
            .await
            .unwrap(),
    );
    let store = experiment_store_from_url(&url).await.unwrap();
    // First-run setup, which also demands an allowed Origin off loopback, makes the
    // installation accept administrator sessions at all.
    let setup = router
        .oneshot(
            Request::builder()
                .method(http::Method::POST)
                .uri("/api/admin/setup")
                .header(http::header::ORIGIN, "https://experiments.example.edu")
                .header(http::header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "username": "unit-test-administrator",
                        "password": "unit-test-password-long-enough"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(setup.status(), StatusCode::OK);
    let now = now();
    seed_session(&store, "administrator", now, now).await;
    let csrf = ("x-csrf-token", SEEDED_CSRF);

    let (allowed, body) = seeded_request(
        &router,
        http::Method::POST,
        MUTATION_PATH,
        &[csrf, ("origin", "https://experiments.example.edu")],
    )
    .await;
    assert_eq!(allowed, StatusCode::OK, "control: {body}");
    let (absent, body) = seeded_request(&router, http::Method::POST, MUTATION_PATH, &[csrf]).await;
    assert_eq!(absent, StatusCode::FORBIDDEN);
    assert!(body.contains("Origin header is required"), "{body}");
}

/// Opens a WebSocket handshake and returns the HTTP status and body of a refusal.
///
/// Every test ticket is invalid, so a handshake that gets past the Origin check still ends in
/// a refusal; callers tell the two apart by the body.
async fn refused_handshake(base_url: &str, path: &str, origin: Option<&str>) -> (u16, String) {
    let mut request = format!(
        "{}{path}?token=not-a-ticket",
        base_url.replacen("http", "ws", 1)
    )
    .into_client_request()
    .unwrap();
    if let Some(origin) = origin {
        request
            .headers_mut()
            .insert("origin", origin.parse().unwrap());
    }
    match connect_async(request).await {
        Err(WsError::Http(response)) => (
            response.status().as_u16(),
            String::from_utf8_lossy(response.body().as_deref().unwrap_or_default()).to_string(),
        ),
        other => panic!("handshake with an invalid ticket was not refused: {other:?}"),
    }
}

/// Game and audio upgrades refuse a foreign or missing Origin before looking at the ticket.
#[tokio::test]
async fn websocket_upgrades_enforce_the_origin_policy() {
    let mut config = voice_enabled_config();
    config.server.public_base_url = "https://experiments.example.edu".to_string();
    let router = TestRouter::new(
        crate::app::build_router(live_game(), config, ServeOptions::default())
            .await
            .unwrap(),
    );
    let (base_url, _server) = spawn_test_server(router).await;

    for path in ["/ws/game/ROOM1", "/ws/audio/ROOM1"] {
        let (status, body) =
            refused_handshake(&base_url, path, Some("https://experiments.example.edu")).await;
        assert_eq!(status, 403, "control {path}: {body}");
        assert!(
            !body.contains("rigin"),
            "control {path}: the configured origin must reach the ticket check: {body}"
        );
        let (status, body) = refused_handshake(&base_url, path, Some("https://evil.example")).await;
        assert_eq!(status, 403, "{path}");
        assert!(
            body.contains("WebSocket origin is not allowed"),
            "{path}: {body}"
        );
        let (status, body) = refused_handshake(&base_url, path, None).await;
        assert_eq!(status, 403, "{path}");
        assert!(body.contains("Origin header is required"), "{path}: {body}");
    }
}

/// An administrator session is revoked once it is idle or old enough, and not before.
#[tokio::test]
async fn administrator_sessions_expire_when_idle_or_too_old() {
    let (router, store, _temp) = router_with_store().await;
    let now = now();

    seed_session(&store, "administrator", now - 60, now - 30).await;
    let (status, _) = seeded_request(&router, http::Method::GET, READ_PATH, &[]).await;
    assert_eq!(status, StatusCode::OK, "control: a recent session works");

    for (label, created_at, last_seen_at) in [
        ("idle", now - 60, now - ADMIN_IDLE_SECONDS - 10),
        ("absolute", now - ADMIN_ABSOLUTE_SECONDS - 10, now),
    ] {
        seed_session(&store, "administrator", created_at, last_seen_at).await;
        let (status, body) = seeded_request(&router, http::Method::GET, READ_PATH, &[]).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{label}: {body}");
        // An expired session is deleted, so even a later request cannot revive it.
        let (again, _) = seeded_request(&router, http::Method::GET, READ_PATH, &[]).await;
        assert_eq!(again, StatusCode::UNAUTHORIZED, "{label} stays revoked");
    }
}

/// Unauthenticated participant creation stops at the bundled ceiling with `429`.
#[tokio::test]
async fn participant_creation_is_refused_beyond_the_process_ceiling() {
    let router = build_router(live_game(), step_five_config(), ServeOptions::default())
        .await
        .unwrap();
    let ceiling = crate::bundled_runtime_limits()
        .participant_creation
        .max_attempts;

    for attempt in 0..ceiling {
        let (status, body) = json_request(
            router.clone(),
            http::Method::POST,
            "/api/participants",
            json!({}),
        )
        .await;
        assert_ne!(
            status,
            StatusCode::TOO_MANY_REQUESTS,
            "attempt {attempt}: {body}"
        );
    }
    let (status, body) = json_request(
        router.clone(),
        http::Method::POST,
        "/api/participants",
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["raw"], "Participant creation rate limit exceeded");
}
