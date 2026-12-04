//! Writes diagnostic text from a game to the session's research log.

use std::fmt;

/// Failure reported when the host could not accept a log entry.
///
/// A failed log call has no effect on the game: the session continues and the
/// entry is simply absent from the research log. Games normally ignore the result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogError {
    message: String,
}

impl LogError {
    /// Returns the host's explanation, such as that the session's log has already closed.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for LogError {
    /// Formats the host's explanation of why the entry was not recorded.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for LogError {}

/// Appends one text to the session's research log, attributed to the game.
///
/// Call it from any [`Game`](crate::Game) method: `init`, `step`, `restore`, the view
/// methods, or `completion`. The text may be arbitrary UTF-8 with no required structure.
/// The call never blocks on storage and never traps the game; the host queues the entry
/// and writes it to the session's event record, where exports show it as a `log` event
/// with source `game`.
///
/// Entries have no size or count limit. A call fails only when the session's log has already
/// closed.
///
/// Logging is a side effect outside the deterministic game state. When the host rebuilds a
/// lost instance by replaying accepted actions, it discards log calls made during replay, so
/// a replayed turn does not log twice. A rejected action may still have logged before it
/// was rejected. Outside a Parlando host, for example in ordinary Rust unit tests, the call
/// discards the text.
///
/// ```
/// // Ignoring the result is the usual choice for diagnostics.
/// let _ = parlando_game_sdk::log("dealt a new hand");
/// ```
pub fn log(text: impl AsRef<str>) -> Result<(), LogError> {
    log_text(text.as_ref())
}

/// Sends the text through the host's `parlando:game/logging` import.
#[cfg(target_arch = "wasm32")]
fn log_text(text: &str) -> Result<(), LogError> {
    crate::__bindings::parlando::game::logging::log(text).map_err(|message| LogError { message })
}

/// Discards the text, since no session log exists outside a host.
#[cfg(not(target_arch = "wasm32"))]
fn log_text(_text: &str) -> Result<(), LogError> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Native builds accept entries of any size.
    #[test]
    fn native_logging_accepts_any_entry() {
        assert_eq!(log("diagnostic"), Ok(()));
        assert_eq!(log("x".repeat(1024 * 1024)), Ok(()));
    }
}
