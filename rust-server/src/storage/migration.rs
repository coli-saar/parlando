//! Automatic upgrades of research databases to the current schema version.
//!
//! Every Parlando research database records its schema version in `schema_migrations`. When a
//! server starts, it hands each database file it will open to [`migrate_databases`] before any
//! route can read or write it. The upgrade walks the ordered chain in [`MIGRATIONS`], one step
//! per version: it first writes a consistent backup beside the database, then applies each step
//! in its own transaction that also records the step's target version, and finally verifies
//! integrity and foreign keys. An interrupted upgrade therefore leaves the database at the last
//! fully applied version, and the next start resumes from there.
//!
//! [`MigrationProgress`] publishes what the upgrade is doing so that the startup gate can show a
//! progress bar while the server is not yet serving its routes. `SqliteExperimentStore::connect`
//! relies on this module having run: it accepts only [`CURRENT_SCHEMA_VERSION`].
//!
//! To change the schema, append one [`Migration`] whose `to` is the next version, update the
//! table definitions in `schema.rs` to the new design, and add a test that upgrades a database
//! written at the previous version.

use super::now_iso;
use anyhow::{anyhow, bail, ensure, Context, Result};
use futures_util::future::BoxFuture;
use serde::Serialize;
use serde_json::Value;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// Schema version that this release creates and that the store accepts when it opens a database.
pub(crate) const CURRENT_SCHEMA_VERSION: i64 = MIGRATIONS[MIGRATIONS.len() - 1].to;

/// Applies one step's data and table changes inside the transaction that records its version.
type MigrationStep =
    for<'a> fn(&'a mut SqliteConnection, &'a MigrationProgress) -> BoxFuture<'a, Result<()>>;

/// One upgrade from version `to - 1` to version `to`.
struct Migration {
    /// Schema version that the database has after this step commits.
    to: i64,
    /// Operator-facing summary shown on the startup progress page.
    description: &'static str,
    /// Transformation applied inside the step's transaction.
    apply: MigrationStep,
}

/// Ordered, contiguous upgrade chain. The first entry fixes the oldest version that this
/// release can upgrade; the last entry fixes [`CURRENT_SCHEMA_VERSION`].
const MIGRATIONS: &[Migration] = &[
    Migration {
        to: 18,
        description: "Rename stored participant results' final_observation to final_view",
        apply: rename_final_observation_step,
    },
    Migration {
        to: 19,
        description: "Remove the agent action timeout from stored experiment configurations",
        apply: remove_agent_action_timeout_step,
    },
];

/// Oldest stored schema version that the chain can bring forward.
const OLDEST_MIGRATABLE_VERSION: i64 = MIGRATIONS[0].to - 1;

/// Startup stage reported to the progress page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StartupPhase {
    /// Database versions are being inspected.
    #[default]
    Checking,
    /// At least one database is being upgraded.
    Migrating,
    /// Databases are current; games and routes are being prepared.
    Starting,
}

/// Point-in-time view of startup progress, serialized for the progress page.
#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct MigrationSnapshot {
    /// Current startup stage.
    pub phase: StartupPhase,
    /// Number of databases that need an upgrade.
    pub databases_total: usize,
    /// Number of those databases whose upgrade has finished, successfully or not.
    pub databases_done: usize,
    /// Label of the database being upgraded.
    pub database: Option<String>,
    /// Description of the step being applied.
    pub step: Option<String>,
    /// Completed share of all pending steps, between 0 and 1.
    pub fraction: f64,
    #[serde(skip)]
    steps_total: usize,
    #[serde(skip)]
    steps_done: usize,
    #[serde(skip)]
    step_fraction: f64,
}

/// Shared progress record written by the migration runner and read by the startup gate.
#[derive(Debug, Default)]
pub(crate) struct MigrationProgress(Mutex<MigrationSnapshot>);

impl MigrationProgress {
    /// Returns the current progress with the overall completed fraction filled in.
    pub(crate) fn snapshot(&self) -> MigrationSnapshot {
        let mut snapshot = self.lock().clone();
        snapshot.fraction = match snapshot.phase {
            StartupPhase::Checking => 0.0,
            StartupPhase::Starting => 1.0,
            StartupPhase::Migrating if snapshot.steps_total == 0 => 0.0,
            StartupPhase::Migrating => ((snapshot.steps_done as f64 + snapshot.step_fraction)
                / snapshot.steps_total as f64)
                .clamp(0.0, 1.0),
        };
        snapshot
    }

    /// Marks database work as finished; the server is now preparing its routes.
    pub(crate) fn starting(&self) {
        let mut state = self.lock();
        state.phase = StartupPhase::Starting;
        state.database = None;
        state.step = None;
    }

    /// Reports the completed share of the step that is currently running.
    pub(crate) fn step_fraction(&self, fraction: f64) {
        self.lock().step_fraction = fraction.clamp(0.0, 1.0);
    }

    /// Locks the record, recovering from a panicked writer because the data is advisory.
    fn lock(&self) -> std::sync::MutexGuard<'_, MigrationSnapshot> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// One database whose stored version is older than [`CURRENT_SCHEMA_VERSION`].
struct PendingMigration {
    label: String,
    path: PathBuf,
    from: i64,
}

/// Upgrades every listed database file to [`CURRENT_SCHEMA_VERSION`].
///
/// Each entry pairs an operator-facing label with a database path. Missing files and empty
/// databases need no upgrade; the store initializes them when it opens them. The result maps
/// the label of every database that could not be brought to the current version to the reason,
/// so that callers can keep the remaining databases in service. A failed database is left at
/// its last fully applied version, and any backup written for it stays beside it.
pub(crate) async fn migrate_databases(
    databases: Vec<(String, PathBuf)>,
    progress: &MigrationProgress,
) -> BTreeMap<String, anyhow::Error> {
    let mut failures = BTreeMap::new();
    let mut pending = Vec::new();
    for (label, path) in databases {
        match pending_migration(&path).await {
            Ok(Some(from)) => pending.push(PendingMigration { label, path, from }),
            Ok(None) => {}
            Err(error) => {
                failures.insert(label, error);
            }
        }
    }
    {
        let mut state = progress.lock();
        state.phase = StartupPhase::Migrating;
        state.databases_total = pending.len();
        state.steps_total = pending
            .iter()
            .map(|database| (CURRENT_SCHEMA_VERSION - database.from) as usize)
            .sum();
    }
    for database in pending {
        let steps = (CURRENT_SCHEMA_VERSION - database.from) as usize;
        let steps_before = progress.lock().steps_done;
        tracing::info!(database = %database.label, from = database.from, to = CURRENT_SCHEMA_VERSION, "migrating database schema");
        match migrate_database(&database, progress).await {
            Ok(backup) => {
                tracing::info!(database = %database.label, backup = %backup.display(), "migrated database schema")
            }
            Err(error) => {
                tracing::error!(database = %database.label, error = %format!("{error:#}"), "database schema migration failed");
                failures.insert(database.label, error);
            }
        }
        let mut state = progress.lock();
        state.steps_done = steps_before + steps;
        state.step_fraction = 0.0;
        state.databases_done += 1;
    }
    progress.starting();
    failures
}

/// Upgrades the single database named by a `sqlite:///` URL, failing if it cannot be upgraded.
/// In-memory databases are always created at the current version and need no upgrade.
pub(crate) async fn migrate_database_url(
    database_url: &str,
    progress: &MigrationProgress,
) -> Result<()> {
    let Some(path) = database_url
        .strip_prefix("sqlite:///")
        .filter(|path| *path != ":memory:")
    else {
        progress.starting();
        return Ok(());
    };
    let label = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    if let Some((label, error)) = migrate_databases(vec![(label, path.into())], progress)
        .await
        .pop_first()
    {
        return Err(error.context(format!("upgrading database {label}")));
    }
    Ok(())
}

/// Reads the stored schema version from an open database. `None` means the database has no
/// tables yet. A database with tables but no version record is not a Parlando database.
pub(super) async fn stored_schema_version(
    connection: &mut SqliteConnection,
) -> Result<Option<i64>> {
    let tables = sqlx::query_scalar::<_, String>(
        "select name from sqlite_master where type = 'table' and name not like 'sqlite_%'",
    )
    .fetch_all(&mut *connection)
    .await?;
    if tables.is_empty() {
        return Ok(None);
    }
    if !tables.iter().any(|table| table == "schema_migrations") {
        bail!("database has no Parlando schema version; it was not created by Parlando");
    }
    Ok(Some(
        sqlx::query_scalar::<_, Option<i64>>("select max(version) from schema_migrations")
            .fetch_one(&mut *connection)
            .await?
            .unwrap_or(0),
    ))
}

/// Returns the stored version of a database that needs an upgrade, or `None` when it is
/// absent, empty or current. Versions outside the upgrade chain are errors.
async fn pending_migration(path: &Path) -> Result<Option<i64>> {
    if !path.exists() {
        return Ok(None);
    }
    let mut connection = open(path).await?;
    let version = stored_schema_version(&mut connection).await;
    connection.close().await?;
    let Some(version) = version? else {
        return Ok(None);
    };
    if version == CURRENT_SCHEMA_VERSION {
        return Ok(None);
    }
    ensure!(
        version < CURRENT_SCHEMA_VERSION,
        "database schema version {version} is newer than version {CURRENT_SCHEMA_VERSION} of this Parlando release"
    );
    ensure!(
        version >= OLDEST_MIGRATABLE_VERSION,
        "database schema version {version} is older than version {OLDEST_MIGRATABLE_VERSION}, the oldest version this Parlando release can upgrade"
    );
    Ok(Some(version))
}

/// Backs up one database, applies every pending step transactionally, and verifies the result.
/// Returns the backup path.
async fn migrate_database(
    database: &PendingMigration,
    progress: &MigrationProgress,
) -> Result<PathBuf> {
    let mut connection = open(&database.path).await?;
    let result = migrate_open_database(&mut connection, database, progress).await;
    connection.close().await?;
    result
}

/// Runs the upgrade on an already opened connection; see [`migrate_database`].
async fn migrate_open_database(
    connection: &mut SqliteConnection,
    database: &PendingMigration,
    progress: &MigrationProgress,
) -> Result<PathBuf> {
    {
        let mut state = progress.lock();
        state.database = Some(database.label.clone());
        state.step = Some("Backing up the database".to_string());
        state.step_fraction = 0.0;
    }
    let backup = backup_path(&database.path, database.from)?;
    sqlx::query("vacuum into ?")
        .bind(backup.to_string_lossy().as_ref())
        .execute(&mut *connection)
        .await
        .with_context(|| format!("writing backup {}", backup.display()))?;

    for migration in MIGRATIONS.iter().filter(|step| step.to > database.from) {
        {
            let mut state = progress.lock();
            state.step = Some(migration.description.to_string());
            state.step_fraction = 0.0;
        }
        let mut transaction = connection.begin().await?;
        (migration.apply)(&mut transaction, progress)
            .await
            .with_context(|| format!("applying schema version {}", migration.to))?;
        sqlx::query("insert into schema_migrations (version, applied_at) values (?, ?)")
            .bind(migration.to)
            .bind(now_iso())
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;
        let mut state = progress.lock();
        state.steps_done += 1;
        state.step_fraction = 0.0;
    }

    progress.lock().step = Some("Verifying the database".to_string());
    let integrity = sqlx::query_scalar::<_, String>("pragma integrity_check")
        .fetch_all(&mut *connection)
        .await?;
    ensure!(
        integrity == ["ok"],
        "integrity check failed after migration: {}",
        integrity.join("; ")
    );
    let violations = sqlx::query("pragma foreign_key_check")
        .fetch_all(&mut *connection)
        .await?;
    ensure!(
        violations.is_empty(),
        "{} foreign-key violations after migration",
        violations.len()
    );
    Ok(backup)
}

/// Opens an existing database file without changing its persistent journal mode, so that
/// inspecting a foreign database leaves it untouched.
async fn open(path: &Path) -> Result<SqliteConnection> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(false)
        .busy_timeout(Duration::from_secs(5));
    SqliteConnection::connect_with(&options)
        .await
        .with_context(|| format!("opening {}", path.display()))
}

/// Names a fresh backup file beside the database, recording the source version and time.
fn backup_path(path: &Path, version: i64) -> Result<PathBuf> {
    let stem = path
        .file_stem()
        .ok_or_else(|| anyhow!("database path {} has no file name", path.display()))?
        .to_string_lossy();
    let timestamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ");
    let backup = path.with_file_name(format!("{stem}.schema{version}-backup-{timestamp}.sqlite"));
    ensure!(
        !backup.exists(),
        "backup {} already exists",
        backup.display()
    );
    Ok(backup)
}

/// Schema 17 → 18: renames the stored participant-result key `final_observation` to
/// `final_view`. Results occur in `session_participants.terminal_result_json` and inside the
/// `participant_results` map of `sessions.session_end_json` and of `session_ended` event
/// payloads. Only the structural key is renamed; game-defined values are left untouched.
fn rename_final_observation_step<'a>(
    connection: &'a mut SqliteConnection,
    progress: &'a MigrationProgress,
) -> BoxFuture<'a, Result<()>> {
    Box::pin(async move {
        type Rewrite = fn(&mut Value) -> Result<bool>;
        let targets: [(&str, &str, &str, Rewrite); 3] = [
            (
                "session_participants",
                "terminal_result_json",
                "",
                rename_participant_result,
            ),
            ("sessions", "session_end_json", "", rename_in_session_end),
            (
                "session_events",
                "payload_json",
                "and event_type = 'session_ended'",
                rename_in_session_end,
            ),
        ];
        let mut rows = Vec::new();
        for (table, column, filter, rewrite) in targets {
            let found = sqlx::query_as::<_, (i64, String)>(&format!(
                "select rowid, {column} from {table} \
                 where instr({column}, '\"final_observation\"') > 0 {filter}"
            ))
            .fetch_all(&mut *connection)
            .await?;
            rows.extend(
                found
                    .into_iter()
                    .map(|(rowid, json)| (table, column, rewrite, rowid, json)),
            );
        }
        let total = rows.len().max(1) as f64;
        for (index, (table, column, rewrite, rowid, json)) in rows.into_iter().enumerate() {
            let mut value: Value = serde_json::from_str(&json)
                .with_context(|| format!("reading {table}.{column} of row {rowid}"))?;
            if rewrite(&mut value).with_context(|| format!("{table}.{column} of row {rowid}"))? {
                sqlx::query(&format!("update {table} set {column} = ? where rowid = ?"))
                    .bind(serde_json::to_string(&value)?)
                    .bind(rowid)
                    .execute(&mut *connection)
                    .await?;
            }
            progress.step_fraction((index + 1) as f64 / total);
        }
        Ok(())
    })
}

/// Schema 18 → 19: agents no longer have an action timeout, so the key
/// `agents.human_vs_agent.act_timeout_seconds` is removed from every stored experiment
/// configuration, in `experiments.config_json` and in each row of
/// `experiment_config_revisions.config_json`. The configuration reader rejects unknown keys,
/// so a leftover key would make a stored experiment unreadable. The removed value has no
/// replacement: the runtime waits for agent callbacks without a time limit, so it cannot be
/// recovered from the new model. The backup retains it.
fn remove_agent_action_timeout_step<'a>(
    connection: &'a mut SqliteConnection,
    progress: &'a MigrationProgress,
) -> BoxFuture<'a, Result<()>> {
    Box::pin(async move {
        let mut rows = Vec::new();
        for table in ["experiments", "experiment_config_revisions"] {
            let found = sqlx::query_as::<_, (i64, String)>(&format!(
                "select rowid, config_json from {table} \
                 where instr(config_json, '\"act_timeout_seconds\"') > 0"
            ))
            .fetch_all(&mut *connection)
            .await?;
            rows.extend(found.into_iter().map(|(rowid, json)| (table, rowid, json)));
        }
        let total = rows.len().max(1) as f64;
        for (index, (table, rowid, json)) in rows.into_iter().enumerate() {
            let mut value: Value = serde_json::from_str(&json)
                .with_context(|| format!("reading {table}.config_json of row {rowid}"))?;
            if remove_action_timeout(&mut value) {
                sqlx::query(&format!(
                    "update {table} set config_json = ? where rowid = ?"
                ))
                .bind(serde_json::to_string(&value)?)
                .bind(rowid)
                .execute(&mut *connection)
                .await?;
            }
            progress.step_fraction((index + 1) as f64 / total);
        }
        Ok(())
    })
}

/// Removes the action timeout from one stored configuration. Returns whether it changed.
fn remove_action_timeout(config: &mut Value) -> bool {
    config
        .pointer_mut("/agents/human_vs_agent")
        .and_then(Value::as_object_mut)
        .is_some_and(|agent| agent.remove("act_timeout_seconds").is_some())
}

/// Renames the key in one participant result. Returns whether the value changed.
fn rename_participant_result(result: &mut Value) -> Result<bool> {
    let Some(result) = result.as_object_mut() else {
        return Ok(false);
    };
    let Some(view) = result.remove("final_observation") else {
        return Ok(false);
    };
    ensure!(
        !result.contains_key("final_view"),
        "participant result has both final_observation and final_view"
    );
    result.insert("final_view".to_string(), view);
    Ok(true)
}

/// Renames the key in every result of a session-end value. Returns whether any changed.
fn rename_in_session_end(end: &mut Value) -> Result<bool> {
    let mut changed = false;
    if let Some(results) = end
        .get_mut("participant_results")
        .and_then(Value::as_object_mut)
    {
        for result in results.values_mut() {
            changed |= rename_participant_result(result)?;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The chain must name each version exactly once, in order, so that every stored version
    /// between the oldest supported one and the current one has exactly one way forward.
    #[test]
    fn migration_chain_is_contiguous() {
        for pair in MIGRATIONS.windows(2) {
            assert_eq!(pair[1].to, pair[0].to + 1);
        }
        assert_eq!(CURRENT_SCHEMA_VERSION, 19);
        assert_eq!(OLDEST_MIGRATABLE_VERSION, 17);
    }

    /// Removes only the agent action timeout and leaves game-defined data unchanged.
    #[test]
    fn action_timeout_removal_touches_only_the_agent_setting() {
        let mut config = serde_json::json!({
            "agents": {"mode": "human_vs_agent", "human_vs_agent": {
                "factory": "x", "act_timeout_seconds": 30.0, "invalid_action_limit": 3}},
            "game": {"act_timeout_seconds": 7}
        });
        assert!(remove_action_timeout(&mut config));
        assert!(config["agents"]["human_vs_agent"]
            .get("act_timeout_seconds")
            .is_none());
        assert_eq!(
            config["agents"]["human_vs_agent"]["invalid_action_limit"],
            3
        );
        assert_eq!(config["game"]["act_timeout_seconds"], 7);
        assert!(!remove_action_timeout(&mut config));
    }

    /// Renames only the structural result key and leaves game-defined data unchanged.
    #[test]
    fn rename_touches_only_result_keys() {
        let mut end = serde_json::json!({
            "cause": {"type": "completed"},
            "completion": {"final_observation": "game data"},
            "participant_results": {
                "A": {"outcome": "completed", "final_observation": {"final_observation": 1}},
                "B": {"outcome": "completed", "final_view": null}
            }
        });
        assert!(rename_in_session_end(&mut end).unwrap());
        assert_eq!(end["completion"]["final_observation"], "game data");
        assert_eq!(
            end["participant_results"]["A"]["final_view"]["final_observation"],
            1
        );
        assert!(end["participant_results"]["A"]
            .get("final_observation")
            .is_none());
        assert!(!rename_in_session_end(&mut end).unwrap());
    }
}
