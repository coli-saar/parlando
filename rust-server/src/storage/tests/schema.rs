use super::*;
use std::collections::BTreeMap;

/// Confirms the schema contains both evaluation data and the isolated credential table.
#[tokio::test]
async fn sqlite_schema_has_evaluation_and_administrator_tables() {
    let store = SqliteExperimentStore::connect("sqlite:///:memory:")
        .await
        .unwrap();
    let tables = store.table_names().await.unwrap();

    assert_eq!(
        tables,
        vec![
            "administrator_credential",
            "administrator_sessions",
            "consent_declarations",
            "experiment_config_revisions",
            "experiment_secrets",
            "experiments",
            "game_secrets",
            "game_settings",
            "participants",
            "prolific_submissions",
            "schema_migrations",
            "session_events",
            "session_participants",
            "sessions",
        ]
    );
    let experiment_columns = sqlx::query_scalar::<_, String>(
        "select name from pragma_table_info('experiments') order by cid",
    )
    .fetch_all(&store.pool)
    .await
    .unwrap();
    assert!(!experiment_columns.iter().any(|column| column == "obsolete"));
    let session_columns = sqlx::query_scalar::<_, String>(
        "select name from pragma_table_info('sessions') order by cid",
    )
    .fetch_all(&store.pool)
    .await
    .unwrap();
    assert!(session_columns.iter().any(|column| column == "purpose"));
    let game_setting_columns = sqlx::query_scalar::<_, String>(
        "select name from pragma_table_info('game_settings') order by cid",
    )
    .fetch_all(&store.pool)
    .await
    .unwrap();
    assert!(!game_setting_columns
        .iter()
        .any(|column| column.contains("workspace")));
    let schema_version = sqlx::query_scalar::<_, i64>("select max(version) from schema_migrations")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    assert_eq!(schema_version, 19);
}

/// Confirms first setup wins atomically and survives reopening the SQLite database.
#[tokio::test]
async fn sqlite_admin_setup_is_atomic_and_persistent() {
    let temp = tempdir().expect("tempdir");
    let database_url = format!("sqlite:///{}", temp.path().join("admin.sqlite").display());
    let store = SqliteExperimentStore::connect(&database_url).await.unwrap();
    let credential = StoredAdminCredential {
        username: "researcher".to_string(),
        password_hash: "$argon2id$test-hash".to_string(),
        role: "administrator".to_string(),
    };

    assert!(store
        .create_admin_credential(credential.clone())
        .await
        .unwrap());
    assert!(!store
        .create_admin_credential(StoredAdminCredential {
            username: "second".to_string(),
            ..credential.clone()
        })
        .await
        .unwrap());
    drop(store);

    let reopened = SqliteExperimentStore::connect(&database_url).await.unwrap();
    assert_eq!(reopened.admin_credential().await.unwrap(), Some(credential));
}

/// Columns that store participant results, each with the filter that selects result rows.
const RESULT_COLUMNS: [(&str, &str); 3] = [
    ("session_participants", "terminal_result_json"),
    ("sessions", "session_end_json"),
    ("session_events", "payload_json"),
];

/// Replaces the stored schema version, as a database written by another release would have it.
async fn stamp_schema_version(pool: &SqlitePool, version: i64) {
    sqlx::query("delete from schema_migrations")
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("insert into schema_migrations (version, applied_at) values (?, ?)")
        .bind(version)
        .bind(now_iso())
        .execute(pool)
        .await
        .unwrap();
}

/// Counts result rows whose JSON still contains `key`.
async fn rows_containing(pool: &SqlitePool, key: &str) -> i64 {
    let mut total = 0;
    for (table, column) in RESULT_COLUMNS {
        total += sqlx::query_scalar::<_, i64>(&format!(
            "select count(*) from {table} where instr({column}, ?) > 0"
        ))
        .bind(format!("\"{key}\""))
        .fetch_one(pool)
        .await
        .unwrap();
    }
    total
}

/// Writes one ended session whose results use the schema-17 key `final_observation`.
async fn write_schema_17_session(store: &SqliteExperimentStore) {
    let session_id = running_test_session(store, "legacy").await;
    let participant_id = store
        .upsert_participant(ParticipantRecord {
            experiment_id: "legacy".to_string(),
            participant_kind: "human".to_string(),
            identity_provider: "direct".to_string(),
            external_id: None,
            metadata: Value::Null,
        })
        .await
        .unwrap();
    store
        .add_session_participant(SessionParticipantRecord {
            experiment_id: "legacy".to_string(),
            session_id,
            participant_id,
            participant_session_id: "legacy-handle".to_string(),
            role: "A".to_string(),
            connection_status: "connected".to_string(),
        })
        .await
        .unwrap();
    let end = SessionEnd {
        cause: SessionEndCause::IdleTimedOut,
        completion: None,
        participant_results: HashMap::from([(
            "A".to_string(),
            ParticipantResult {
                outcome: crate::protocol::ParticipantOutcomeKind::IdleLimitReached,
                reason: "idle_timeout".to_string(),
                completion: None,
                final_view: Some(json!({"turn": 4, "final_view_note": "game data"})),
                handoff: None,
            },
        )]),
    };
    store
        .end_session(
            SessionEventRecord {
                experiment_id: "legacy".to_string(),
                session_id,
                event_type: "session_ended".to_string(),
                actor_participant_id: None,
                actor_role: None,
                payload: serde_json::to_value(&end).unwrap(),
                game_state: None,
            },
            end,
        )
        .await
        .unwrap();
    for (table, column) in RESULT_COLUMNS {
        sqlx::query(&format!(
            "update {table} set {column} = replace({column}, '\"final_view\"', '\"final_observation\"')"
        ))
        .execute(&store.pool)
        .await
        .unwrap();
    }
    stamp_schema_version(&store.pool, 17).await;
}

/// A schema-17 database is backed up, upgraded to the current version in place, and then
/// opens normally with every stored participant result readable under its new key.
#[tokio::test]
async fn startup_migration_upgrades_schema_17_with_a_backup() {
    let temp = tempdir().expect("tempdir");
    let path = temp.path().join("research.sqlite");
    let database_url = format!("sqlite:///{}", path.display());
    let store = SqliteExperimentStore::connect(&database_url).await.unwrap();
    write_schema_17_session(&store).await;
    assert_eq!(rows_containing(&store.pool, "final_observation").await, 3);
    store.pool.close().await;

    let error = match SqliteExperimentStore::connect(&database_url).await {
        Ok(_) => panic!("an outdated schema must not open without migration"),
        Err(error) => error,
    };
    assert!(error
        .to_string()
        .contains("schema version 17 is not the current version 19"));

    let progress = MigrationProgress::default();
    migrate_database_url(&database_url, &progress)
        .await
        .unwrap();
    let snapshot = progress.snapshot();
    assert_eq!((snapshot.databases_total, snapshot.databases_done), (1, 1));
    assert_eq!(snapshot.fraction, 1.0);

    let store = SqliteExperimentStore::connect(&database_url).await.unwrap();
    assert_eq!(rows_containing(&store.pool, "final_observation").await, 0);
    assert_eq!(rows_containing(&store.pool, "final_view").await, 3);
    let recovered = store
        .terminal_participant_state("legacy", "legacy-handle")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        recovered.result.final_view,
        Some(json!({"turn": 4, "final_view_note": "game data"}))
    );
    let versions =
        sqlx::query_scalar::<_, i64>("select version from schema_migrations order by version")
            .fetch_all(&store.pool)
            .await
            .unwrap();
    assert_eq!(versions, vec![17, 18, 19]);
    store.pool.close().await;

    let backups: Vec<_> = std::fs::read_dir(temp.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("research.schema17-backup-")
        })
        .collect();
    assert_eq!(backups.len(), 1);
    let backup = SqlitePool::connect(&format!("sqlite:///{}", backups[0].display()))
        .await
        .unwrap();
    let backup_version = sqlx::query_scalar::<_, i64>("select max(version) from schema_migrations")
        .fetch_one(&backup)
        .await
        .unwrap();
    assert_eq!(backup_version, 17);
    assert_eq!(rows_containing(&backup, "final_observation").await, 3);
    backup.close().await;

    // A current database needs no work and receives no further backup.
    migrate_database_url(&database_url, &MigrationProgress::default())
        .await
        .unwrap();
    let files = std::fs::read_dir(temp.path()).unwrap().count();
    assert!(files <= 4, "unexpected extra files after a no-op migration");
}

/// A schema-18 database keeps its stored agent configuration readable after step 19 removes
/// the action timeout from the current configuration and from every recorded revision.
#[tokio::test]
async fn startup_migration_removes_the_stored_agent_action_timeout() {
    let temp = tempdir().expect("tempdir");
    let path = temp.path().join("research.sqlite");
    let database_url = format!("sqlite:///{}", path.display());
    let store = SqliteExperimentStore::connect(&database_url).await.unwrap();
    running_test_session(&store, "legacy").await;
    for table in ["experiments", "experiment_config_revisions"] {
        let updated = sqlx::query(&format!(
            "update {table} set config_json = json_set(config_json, '$.agents.human_vs_agent', \
             json('{{\"factory\":\"x\",\"act_timeout_seconds\":12.5,\"invalid_action_limit\":3,\"seed\":null,\"config\":{{}}}}')) \
             where experiment_id = 'legacy'"
        ))
        .execute(&store.pool)
        .await
        .unwrap()
        .rows_affected();
        assert!(updated > 0, "{table} has no row for the test experiment");
    }
    stamp_schema_version(&store.pool, 18).await;
    store.pool.close().await;

    migrate_database_url(&database_url, &MigrationProgress::default())
        .await
        .unwrap();

    let store = SqliteExperimentStore::connect(&database_url).await.unwrap();
    for table in ["experiments", "experiment_config_revisions"] {
        let configs = sqlx::query_scalar::<_, String>(&format!(
            "select config_json from {table} where experiment_id = 'legacy'"
        ))
        .fetch_all(&store.pool)
        .await
        .unwrap();
        assert!(!configs.is_empty());
        for config in configs {
            assert!(!config.contains("act_timeout_seconds"), "{table}: {config}");
            let stored: crate::config::StoredExperimentConfig =
                serde_json::from_str(&config).unwrap();
            assert_eq!(
                stored.agents.human_vs_agent.unwrap().invalid_action_limit,
                3
            );
        }
    }
    let version = sqlx::query_scalar::<_, i64>("select max(version) from schema_migrations")
        .fetch_one(&store.pool)
        .await
        .unwrap();
    assert_eq!(version, 19);
    let backups = std::fs::read_dir(temp.path())
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("research.schema18-backup-")
        })
        .count();
    assert_eq!(backups, 1);
}

/// Databases that cannot be upgraded are reported individually, and the others are upgraded.
#[tokio::test]
async fn startup_migration_reports_each_unupgradable_database() {
    let temp = tempdir().expect("tempdir");
    let mut databases = Vec::new();
    for (label, version) in [("current-minus-one", 17), ("newer", 99), ("ancient", 10)] {
        let path = temp.path().join(format!("{label}.sqlite"));
        let store = SqliteExperimentStore::connect(&format!("sqlite:///{}", path.display()))
            .await
            .unwrap();
        stamp_schema_version(&store.pool, version).await;
        store.pool.close().await;
        databases.push((label.to_string(), path));
    }
    let foreign = temp.path().join("foreign.sqlite");
    std::fs::File::create(&foreign).unwrap();
    let pool = SqlitePool::connect(&format!("sqlite:///{}", foreign.display()))
        .await
        .unwrap();
    sqlx::query("create table existing_data (value text not null)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    databases.push(("foreign".to_string(), foreign));
    databases.push(("missing".to_string(), temp.path().join("missing.sqlite")));

    let failures = migrate_databases(databases, &MigrationProgress::default()).await;
    let messages: BTreeMap<_, _> = failures
        .iter()
        .map(|(label, error)| (label.as_str(), error.to_string()))
        .collect();
    assert_eq!(
        messages.keys().copied().collect::<Vec<_>>(),
        vec!["ancient", "foreign", "newer"]
    );
    assert!(messages["ancient"].contains("older than version 17"));
    assert!(messages["newer"].contains("newer than version 19"));
    assert!(messages["foreign"].contains("no Parlando schema version"));
    assert!(!temp.path().join("missing.sqlite").exists());
    SqliteExperimentStore::connect(&format!(
        "sqlite:///{}",
        temp.path().join("current-minus-one.sqlite").display()
    ))
    .await
    .unwrap();
}

/// Plants rows that break one database invariant, then reports how migration treats the file.
///
/// The database is written at schema 18, so exactly one real step runs. `violation` receives
/// a connection with enforcement of that invariant switched off, as an older release or a
/// manual edit could have left it.
async fn migrate_damaged_schema_18(violation: &str) -> Result<String, String> {
    let temp = tempdir().expect("tempdir");
    let path = temp.path().join("research.sqlite");
    let database_url = format!("sqlite:///{}", path.display());
    let store = SqliteExperimentStore::connect(&database_url).await.unwrap();
    stamp_schema_version(&store.pool, 18).await;
    let mut connection = store.pool.acquire().await.unwrap();
    for statement in violation.split(';').filter(|part| !part.trim().is_empty()) {
        sqlx::query(statement)
            .execute(&mut *connection)
            .await
            .unwrap();
    }
    drop(connection);
    store.pool.close().await;
    migrate_database_url(&database_url, &MigrationProgress::default())
        .await
        .map(|()| String::new())
        .map_err(|error| format!("{error:#}"))
}

/// A database whose rows reference missing parents is reported, not silently adopted.
#[tokio::test]
async fn startup_migration_rejects_foreign_key_violations() {
    let error = migrate_damaged_schema_18(
        "pragma foreign_keys = off; \
         insert into experiment_secrets (experiment_id, secret_key, secret_value, updated_at) \
         values ('no-such-experiment', 'key', 'value', '2026-01-01T00:00:00Z')",
    )
    .await
    .expect_err("a dangling reference must fail the post-migration verification");
    assert!(
        error.contains("foreign-key violations after migration"),
        "{error}"
    );
    // Control: the same migration succeeds when nothing is damaged.
    migrate_damaged_schema_18("select 1")
        .await
        .expect("an undamaged schema-18 database migrates");
}

/// A database that fails SQLite's own integrity check is reported, not silently adopted.
#[tokio::test]
async fn startup_migration_rejects_failed_integrity_checks() {
    let error = migrate_damaged_schema_18(
        "pragma ignore_check_constraints = on; \
         insert into administrator_credential (singleton, username, password_hash, role, created_at) \
         values (2, 'second', 'hash', 'administrator', '2026-01-01T00:00:00Z')",
    )
    .await
    .expect_err("a CHECK violation must fail the post-migration verification");
    assert!(
        error.contains("integrity check failed after migration"),
        "{error}"
    );
}

/// Rejects an existing unversioned database before adding any Parlando tables.
#[tokio::test]
async fn sqlite_does_not_mutate_an_unversioned_existing_database() {
    let temp = tempdir().expect("tempdir");
    let path = temp.path().join("unversioned.sqlite");
    let database_url = format!("sqlite:///{}", path.display());
    std::fs::File::create(&path).unwrap();
    let pool = SqlitePool::connect(&database_url).await.unwrap();
    sqlx::query("create table existing_data (value text not null)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let error = match SqliteExperimentStore::connect(&database_url).await {
        Ok(_) => panic!("unversioned existing database should fail"),
        Err(error) => error,
    };
    assert!(error.to_string().contains("no Parlando schema version"));

    let pool = SqlitePool::connect(&database_url).await.unwrap();
    let tables = sqlx::query_scalar::<_, String>(
        "select name from sqlite_master where type = 'table' order by name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(tables, vec!["existing_data"]);
}

/// Rejects storage URLs for backends that this installation does not implement.
#[tokio::test]
async fn unsupported_database_scheme_fails_clearly() {
    let error = match experiment_store_from_url("postgres://localhost/parlando").await {
        Ok(_) => panic!("unsupported scheme should fail"),
        Err(error) => error,
    };

    assert!(error
        .to_string()
        .contains("unsupported database url scheme"));
}

/// Rejects an absent database URL instead of silently creating an implicit store.
#[tokio::test]
async fn empty_database_url_is_rejected() {
    let error = match experiment_store_from_url("").await {
        Ok(_) => panic!("empty database url should fail"),
        Err(error) => error,
    };

    assert!(error.to_string().contains("database.url is required"));
}

/// Delayed touches cannot shorten a session, and either inclusive expiry cutoff revokes it.
#[tokio::test]
async fn administrator_session_expiry_uses_monotonic_activity_and_fixed_creation_time() {
    let store = SqliteExperimentStore::connect("sqlite:///:memory:")
        .await
        .unwrap();
    for (digest, created_at, last_seen_at) in
        [("absolute", 10, 99), ("idle", 11, 20), ("active", 11, 20)]
    {
        store
            .save_admin_session(StoredAdminSession {
                token_digest: digest.into(),
                role: "administrator".into(),
                csrf_token: "token".into(),
                created_at,
                last_seen_at,
            })
            .await
            .unwrap();
    }
    store.touch_admin_session("active", 21).await.unwrap();
    store.touch_admin_session("active", 19).await.unwrap();
    store.delete_expired_admin_sessions(20, 10).await.unwrap();
    for digest in ["absolute", "idle"] {
        assert!(store.admin_session(digest).await.unwrap().is_none());
    }
    let active = store.admin_session("active").await.unwrap().unwrap();
    assert_eq!((active.created_at, active.last_seen_at), (11, 21));
    store.delete_admin_session("active").await.unwrap();
    store.touch_admin_session("active", 100).await.unwrap();
    assert!(store.admin_session("active").await.unwrap().is_none());
}
