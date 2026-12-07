//! Session construction supplies game and agent instances with handles that share one
//! session sink and carry their source attribution; the participant socket derives a handle
//! for each human participant's browser game code (source `client`). In a live session a
//! successful log call queues the entry for the SQLite writer, which the runtime drains
//! completely at shutdown. Entries are never truncated, dropped or limited in size or number.
//! Headless sessions discard accepted text.

use std::{error::Error, fmt, sync::Arc};

use serde_json::json;
use tokio::{
    sync::{mpsc, oneshot},
    task::JoinHandle,
};

use crate::{
    game::PlayerRole,
    storage::{SessionEventRecord, SharedExperimentStore},
};

/// Failure returned when a session logger cannot accept another message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionLogError {
    /// The session log sink has already closed.
    Closed,
}

impl fmt::Display for SessionLogError {
    /// Formats a stable diagnostic without including rejected log contents.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("session log sink is closed")
    }
}

impl Error for SessionLogError {}

/// Runtime-owned attribution attached to a log entry.
#[derive(Clone)]
enum SessionLogSource {
    Game,
    Agent {
        participant_id: i64,
        role: PlayerRole,
    },
    /// The game's browser code, on behalf of one human participant.
    Client {
        participant_id: i64,
        role: PlayerRole,
    },
}

/// One accepted message waiting for its storage backend.
struct PendingSessionLog {
    source: SessionLogSource,
    text: String,
}

/// Shared sink state used by every scoped handle for one session.
struct SessionLoggerInner {
    sender: Option<mpsc::UnboundedSender<PendingSessionLog>>,
}

/// Cloneable capability for writing arbitrary text to one execution session.
///
/// A successful [`SessionLogger::log`] call means that the sink accepted
/// the entry. Live SQLite persistence happens asynchronously, so success does not
/// guarantee that the entry survives an immediate process failure. The runtime
/// assigns the session and source; callers supply only the text.
#[derive(Clone)]
pub struct SessionLogger {
    inner: Arc<SessionLoggerInner>,
    source: SessionLogSource,
}

/// Execution-owned worker which drains and closes one live session log.
pub(crate) struct SessionLogWriter {
    shutdown: Option<oneshot::Sender<()>>,
    task: JoinHandle<()>,
}

impl fmt::Debug for SessionLogger {
    /// Omits the session sink and attribution from diagnostic formatting.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SessionLogger")
            .field("binding", &"[SESSION-BOUND]")
            .finish()
    }
}

impl SessionLogWriter {
    /// Stops accepting entries, drains the queue, and waits for persistence to finish.
    pub(crate) async fn shutdown(mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        let _ = self.task.await;
    }
}

impl SessionLogger {
    /// Creates a logger for headless execution which discards accepted entries.
    ///
    /// Headless sessions do not use the live SQLite event store. This sink gives
    /// constructors the same logger capability while the runner writes only structured
    /// result and trace artifacts.
    pub(crate) fn headless() -> Self {
        Self {
            inner: Arc::new(SessionLoggerInner { sender: None }),
            source: SessionLogSource::Game,
        }
    }

    /// Creates a logger which deliberately discards entries.
    ///
    /// This constructor is compiled only for Parlando's test-support surface. Production
    /// game and agent values receive runtime-created, session-bound handles.
    #[cfg(any(test, feature = "internal-tools"))]
    pub fn testing() -> Self {
        Self::headless()
    }

    /// Enqueues one arbitrary UTF-8 string for this logger's session and source.
    ///
    /// Contents have no schema and no size or count limit; every entry is persisted in order.
    /// The method is synchronous and never blocks so it can be called from every `Game`
    /// method without performing database I/O. It fails only when the session's sink has
    /// already closed.
    pub fn log(&self, message: impl Into<String>) -> Result<(), SessionLogError> {
        let Some(sender) = self.inner.sender.as_ref() else {
            return Ok(());
        };
        sender
            .send(PendingSessionLog {
                source: self.source.clone(),
                text: message.into(),
            })
            .map_err(|_| SessionLogError::Closed)
    }

    /// Creates the game-scoped handle and asynchronous SQLite writer for one live session.
    pub(crate) fn live(
        store: SharedExperimentStore,
        experiment_id: String,
        session_id: i64,
    ) -> (Self, SessionLogWriter) {
        let (sender, mut receiver) = mpsc::unbounded_channel::<PendingSessionLog>();
        let (shutdown_sender, mut shutdown_receiver) = oneshot::channel();
        let task = tokio::spawn(async move {
            let mut closing = false;
            loop {
                let entry = if closing {
                    receiver.recv().await
                } else {
                    tokio::select! {
                        _ = &mut shutdown_receiver => {
                            receiver.close();
                            closing = true;
                            continue;
                        }
                        entry = receiver.recv() => entry,
                    }
                };
                let Some(entry) = entry else { break };
                let (actor_participant_id, actor_role, source) = match entry.source {
                    SessionLogSource::Game => (None, None, "game"),
                    SessionLogSource::Agent {
                        participant_id,
                        role,
                    } => (
                        Some(participant_id),
                        Some(role.as_str().to_string()),
                        "agent",
                    ),
                    SessionLogSource::Client {
                        participant_id,
                        role,
                    } => (
                        Some(participant_id),
                        Some(role.as_str().to_string()),
                        "client",
                    ),
                };
                if let Err(error) = store
                    .append_session_event(SessionEventRecord {
                        experiment_id: experiment_id.clone(),
                        session_id,
                        event_type: "log".to_string(),
                        actor_participant_id,
                        actor_role,
                        payload: json!({"source": source, "text": entry.text}),
                        game_state: None,
                    })
                    .await
                {
                    tracing::warn!(%error, session_id, "failed to persist session log");
                }
            }
        });
        let logger = Self {
            inner: Arc::new(SessionLoggerInner {
                sender: Some(sender),
            }),
            source: SessionLogSource::Game,
        };
        (
            logger,
            SessionLogWriter {
                shutdown: Some(shutdown_sender),
                task,
            },
        )
    }

    /// Derives an agent-attributed handle while retaining the same session sink.
    pub(crate) fn for_agent(&self, participant_id: i64, role: PlayerRole) -> Self {
        Self {
            inner: self.inner.clone(),
            source: SessionLogSource::Agent {
                participant_id,
                role,
            },
        }
    }

    /// Derives the handle for one human participant's browser game code. It shares the
    /// session's sink with the game and the agent.
    pub(crate) fn for_client(&self, participant_id: i64, role: PlayerRole) -> Self {
        Self {
            inner: self.inner.clone(),
            source: SessionLogSource::Client {
                participant_id,
                role,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirms content is unconstrained and arbitrarily large entries are accepted.
    #[test]
    fn testing_logger_accepts_arbitrary_text_of_any_size() {
        let logger = SessionLogger::testing();
        assert_eq!(logger.log("nul:\0 unicode: 🌳\njson: {not-json}"), Ok(()));
        assert_eq!(logger.log("x".repeat(10 * 1024 * 1024)), Ok(()));
    }

    /// Every entry is queued, however many arrive before the writer runs, and none is lost.
    #[test]
    fn entries_are_never_dropped_while_the_writer_is_busy() {
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let logger = SessionLogger {
            inner: Arc::new(SessionLoggerInner {
                sender: Some(sender),
            }),
            source: SessionLogSource::Game,
        };
        for index in 0..10_000 {
            assert_eq!(logger.log(format!("entry {index}")), Ok(()));
        }
        for index in 0..10_000 {
            assert_eq!(receiver.try_recv().unwrap().text, format!("entry {index}"));
        }
    }

    /// A closed persistence worker fails locally.
    #[test]
    fn closed_queue_reports_closed() {
        let (sender, receiver) = mpsc::unbounded_channel();
        drop(receiver);
        let logger = SessionLogger {
            inner: Arc::new(SessionLoggerInner {
                sender: Some(sender),
            }),
            source: SessionLogSource::Game,
        };
        assert_eq!(logger.log("not persisted"), Err(SessionLogError::Closed));
    }
}
