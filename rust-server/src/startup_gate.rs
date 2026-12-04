//! Serves a listener while startup work, such as database migrations, is still running.
//!
//! A Parlando server binds its port before it upgrades its databases, so that a deployment
//! platform's health check passes during a long migration. Until the startup work hands over
//! its router, the gate answers only three paths: `/health` reports success with the current
//! progress, `/` shows a progress page, and [`PROGRESS_PATH`] returns the progress as JSON.
//! Every other request, including sign-in and participant routes, receives
//! `503 Service Unavailable`. Once startup finishes, every request goes to the real router.

use std::{
    future::{Future, IntoFuture as _},
    net::SocketAddr,
    sync::{Arc, OnceLock},
};

use anyhow::Result;
use axum::{
    extract::{Request, State},
    http::{
        header::{CACHE_CONTROL, RETRY_AFTER},
        StatusCode,
    },
    response::{Html, IntoResponse, Response},
    Json, Router,
};
use serde_json::json;
use tower::ServiceExt as _;

use crate::storage::MigrationProgress;

/// Polled by the progress page; the leading underscore keeps it clear of game identifiers.
const PROGRESS_PATH: &str = "/_parlando/startup";

/// Self-contained progress page shown at `/` while startup work runs.
const PROGRESS_PAGE: &str = include_str!("startup_gate.html");

/// Routing state shared by every request while the server starts.
struct StartupGate {
    progress: Arc<MigrationProgress>,
    ready: OnceLock<Router>,
}

/// Serves `listener` through the startup gate while `startup` prepares the real router.
///
/// `startup` receives no requests; it reports its progress through `progress`. When it
/// returns a router, the gate forwards every later request to it and `on_ready` runs. When it
/// fails, the listener closes and the error is returned. A termination signal stops the server
/// in either state; pending startup work is then dropped, which rolls back an open migration
/// transaction.
pub(crate) async fn serve_after_startup(
    listener: tokio::net::TcpListener,
    progress: Arc<MigrationProgress>,
    startup: impl Future<Output = Result<Router>>,
    on_ready: impl FnOnce(),
) -> Result<()> {
    let gate = Arc::new(StartupGate {
        progress,
        ready: OnceLock::new(),
    });
    let mut server = AbortOnDrop(tokio::spawn(
        axum::serve(
            listener,
            gate_router(gate.clone()).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(crate::app::termination_signal())
        .into_future(),
    ));
    tokio::pin!(startup);
    let router = tokio::select! {
        router = &mut startup => router,
        stopped = &mut server.0 => return Ok(stopped??),
    };
    match router {
        Ok(router) => {
            let _ = gate.ready.set(router);
            on_ready();
            (&mut server.0).await??;
            Ok(())
        }
        Err(error) => {
            Err(error)
        }
    }
}

/// Owns the spawned server task and stops it when dropped.
///
/// Dropping [`serve_after_startup`] (for example when its caller's task is aborted) must close
/// the listener, because a detached server would keep the port and the host's state alive.
struct AbortOnDrop(tokio::task::JoinHandle<std::io::Result<()>>);

impl Drop for AbortOnDrop {
    /// Aborts the server task so the listener closes with its owner.
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Builds the router that answers every request through the gate.
fn gate_router(gate: Arc<StartupGate>) -> Router {
    Router::new().fallback(gate_request).with_state(gate)
}

/// Forwards to the real router once it exists, and otherwise answers from startup progress.
async fn gate_request(State(gate): State<Arc<StartupGate>>, request: Request) -> Response {
    if let Some(router) = gate.ready.get() {
        return match router.clone().oneshot(request).await {
            Ok(response) => response,
            Err(never) => match never {},
        };
    }
    let no_store = [(CACHE_CONTROL, "no-store")];
    match request.uri().path() {
        "/health" => (
            no_store,
            Json(json!({"status": "starting", "startup": gate.progress.snapshot()})),
        )
            .into_response(),
        "/" => (no_store, Html(PROGRESS_PAGE)).into_response(),
        PROGRESS_PATH => (no_store, Json(gate.progress.snapshot())).into_response(),
        _ => (
            StatusCode::SERVICE_UNAVAILABLE,
            [(RETRY_AFTER, "5"), (CACHE_CONTROL, "no-store")],
            "Parlando is upgrading its databases and will be available when the upgrade finishes.\n",
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, routing::get};

    /// Sends one GET request through the gate and returns its status and body.
    async fn get_path(router: &Router, path: &str) -> (StatusCode, String) {
        let response = router
            .clone()
            .oneshot(Request::get(path).body(axum::body::Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    /// Before startup finishes only health, the progress page and its feed respond; afterwards
    /// every path reaches the real router.
    #[tokio::test]
    async fn gate_blocks_routes_until_startup_hands_over_its_router() {
        let gate = Arc::new(StartupGate {
            progress: Arc::default(),
            ready: OnceLock::new(),
        });
        let router = gate_router(gate.clone());

        let (status, body) = get_path(&router, "/health").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("\"starting\""));
        let (status, body) = get_path(&router, "/").await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains(PROGRESS_PATH));
        let (status, body) = get_path(&router, PROGRESS_PATH).await;
        assert_eq!(status, StatusCode::OK);
        assert!(body.contains("\"phase\":\"checking\""));
        for path in ["/login", "/api/hosting/packages", "/game/admin"] {
            assert_eq!(
                get_path(&router, path).await.0,
                StatusCode::SERVICE_UNAVAILABLE
            );
        }

        gate.ready
            .set(
                Router::new()
                    .route("/", get(|| async { "dashboard" }))
                    .route("/login", get(|| async { "sign in" })),
            )
            .unwrap();
        assert_eq!(
            get_path(&router, "/").await,
            (StatusCode::OK, "dashboard".into())
        );
        assert_eq!(
            get_path(&router, "/login").await,
            (StatusCode::OK, "sign in".into())
        );
        assert_eq!(
            get_path(&router, PROGRESS_PATH).await.0,
            StatusCode::NOT_FOUND
        );
    }

    /// A real listener answers health checks while startup is still running.
    #[tokio::test]
    async fn listener_answers_health_checks_during_startup() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (release, released) = tokio::sync::oneshot::channel::<()>();
        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(serve_after_startup(
            listener,
            Arc::default(),
            async move {
                let _ = released.await;
                Ok(Router::new().route("/health", get(|| async { "ok" })))
            },
            move || {
                let _ = ready_tx.send(());
            },
        ));

        let response = raw_get(address, "/health").await;
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(response.contains("\"starting\""));
        assert!(raw_get(address, "/login").await.starts_with("HTTP/1.1 503"));

        release.send(()).unwrap();
        ready_rx.await.unwrap();
        let response = raw_get(address, "/health").await;
        assert!(response.ends_with("ok"), "{response}");
        server.abort();
    }

    /// Issues a minimal HTTP/1.1 GET and returns the whole response text.
    async fn raw_get(address: SocketAddr, path: &str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream
            .write_all(
                format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    }
}
