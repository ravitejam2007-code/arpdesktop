use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::errors::AppError;
use crate::events::now_rfc3339;
use crate::security::sha256_hex;

const MIGRATIONS: [(i64, &str, &str); 4] = [
    (
        1,
        "0001_initial.sql",
        include_str!("../../migrations/0001_initial.sql"),
    ),
    (
        2,
        "0002_provider_catalogue_metadata.sql",
        include_str!("../../migrations/0002_provider_catalogue_metadata.sql"),
    ),
    (
        3,
        "0003_patch_file_contents.sql",
        include_str!("../../migrations/0003_patch_file_contents.sql"),
    ),
    (
        4,
        "0004_command_execution_metadata.sql",
        include_str!("../../migrations/0004_command_execution_metadata.sql"),
    ),
];

/// Expected 13 approved tables from `docs/09-data-storage.md`.
pub const EXPECTED_TABLES: [&str; 13] = [
    "approvals",
    "messages",
    "model_cache",
    "patches",
    "patch_files",
    "projects",
    "provider_configs",
    "schema_migrations",
    "session_summaries",
    "sessions",
    "settings",
    "tool_runs",
    "turns",
];

/// Expected 8 explicitly indexed queries from `docs/09-data-storage.md`.
pub const EXPECTED_INDEXES: [&str; 8] = [
    "idx_approvals_session_turn_status",
    "idx_messages_session_seq",
    "idx_patch_files_patch_path",
    "idx_patches_turn_created",
    "idx_session_summaries_session_created",
    "idx_sessions_project_updated",
    "idx_tool_runs_turn_started",
    "idx_turns_session_started",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct DbVerificationSummary {
    pub db_path: String,
    pub migration_version: i64,
    pub table_count: usize,
    pub index_count: usize,
    pub foreign_keys_enabled: bool,
    pub journal_mode: String,
    pub integrity_ok: bool,
    pub recovered_orphaned_turns: usize,
}

/// Thread-safe SQLite repository & migration service enforcing short transactions,
/// foreign keys, WAL mode, busy timeout, and checksum-verified migrations.
#[derive(Clone)]
pub struct StorageService {
    db_path: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl StorageService {
    /// Opens or creates SQLite at `db_path`, applies pragmas, runs versioned migrations,
    /// recovers orphaned turns, and validates database integrity.
    pub fn open_and_initialize(
        db_path: impl AsRef<Path>,
    ) -> Result<(Self, DbVerificationSummary), AppError> {
        let db_path = db_path.as_ref().to_path_buf();
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                AppError::storage(format!("Failed to create app data directory: {e}"))
            })?;
        }

        let conn = Connection::open(&db_path)
            .map_err(|e| AppError::storage(format!("Failed to open SQLite database: {e}")))?;

        configure_connection(&conn)?;

        let service = Self {
            db_path,
            conn: Arc::new(Mutex::new(conn)),
        };

        service.run_migrations()?;
        let recovered_orphaned_turns = service.recover_orphaned_turns()?;
        let summary = service.verify_integrity(recovered_orphaned_turns)?;

        Ok((service, summary))
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn run_migrations(&self) -> Result<(), AppError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::storage("Database mutex poisoned during migration"))?;

        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| {
                AppError::storage(format!("Failed to start migration transaction: {e}"))
            })?;

        tx.execute(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version     INTEGER PRIMARY KEY,
                checksum    TEXT NOT NULL,
                applied_at  TEXT NOT NULL
            )",
            [],
        )
        .map_err(|e| AppError::storage(format!("Failed to ensure schema_migrations: {e}")))?;

        for (version, name, sql) in MIGRATIONS {
            let expected_checksum = sha256_hex(sql.as_bytes());
            let existing_checksum: Option<String> = {
                let mut stmt = tx
                    .prepare("SELECT checksum FROM schema_migrations WHERE version = ?1")
                    .map_err(|e| {
                        AppError::storage(format!("Failed to query schema_migrations: {e}"))
                    })?;
                let mut rows = stmt.query(params![version]).map_err(|e| {
                    AppError::storage(format!("Failed to execute migration query: {e}"))
                })?;
                if let Some(row) = rows
                    .next()
                    .map_err(|e| AppError::storage(format!("Failed to read migration row: {e}")))?
                {
                    Some(row.get::<_, String>(0).map_err(|e| {
                        AppError::storage(format!("Failed to decode checksum: {e}"))
                    })?)
                } else {
                    None
                }
            };

            match existing_checksum {
                Some(found) if found == expected_checksum => {}
                Some(_) => {
                    return Err(AppError::storage(format!(
                        "Migration v{version} ({name}) checksum mismatch; aborting safely without modifying schema"
                    )));
                }
                None => {
                    tx.execute_batch(sql)
                        .map_err(|e| AppError::storage(format!("Failed to execute {name}: {e}")))?;
                    tx.execute(
                        "INSERT INTO schema_migrations (version, checksum, applied_at) VALUES (?1, ?2, ?3)",
                        params![version, expected_checksum, now_rfc3339()],
                    )
                    .map_err(|e| {
                        AppError::storage(format!("Failed to record schema_migrations entry: {e}"))
                    })?;
                }
            }
        }

        tx.commit().map_err(|e| {
            AppError::storage(format!("Failed to commit migration transaction: {e}"))
        })?;
        Ok(())
    }

    pub fn recover_orphaned_turns(&self) -> Result<usize, AppError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::storage("Database mutex poisoned during orphan recovery"))?;

        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| AppError::storage(format!("Failed to begin orphan recovery tx: {e}")))?;

        let now = now_rfc3339();
        let recovered_turns = tx
            .execute(
                "UPDATE turns
                 SET status = 'interrupted',
                     ended_at = COALESCE(ended_at, ?1),
                     cancel_reason = COALESCE(cancel_reason, 'app_restart_recovery')
                 WHERE status IN ('created', 'validating', 'streaming', 'tool_pending', 'tool_running', 'waiting_approval')",
                params![now],
            )
            .map_err(|e| AppError::storage(format!("Failed to recover orphaned turns: {e}")))?;

        tx.execute(
            "UPDATE approvals
             SET status = 'cancelled',
                 decided_at = COALESCE(decided_at, ?1)
             WHERE status = 'pending'",
            params![now],
        )
        .map_err(|e| AppError::storage(format!("Failed to cancel orphaned approvals: {e}")))?;

        tx.execute(
            "UPDATE sessions
             SET status = 'interrupted',
                 updated_at = ?1
             WHERE status IN ('working', 'needs_approval')",
            params![now],
        )
        .map_err(|e| AppError::storage(format!("Failed to update orphaned sessions: {e}")))?;

        tx.commit()
            .map_err(|e| AppError::storage(format!("Failed to commit orphan recovery tx: {e}")))?;

        Ok(recovered_turns)
    }

    pub fn verify_integrity(
        &self,
        recovered_orphaned_turns: usize,
    ) -> Result<DbVerificationSummary, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::storage("Database mutex poisoned during integrity check"))?;

        let fk_enabled: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .map_err(|e| AppError::storage(format!("Failed to read PRAGMA foreign_keys: {e}")))?;

        let journal_mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .map_err(|e| AppError::storage(format!("Failed to read PRAGMA journal_mode: {e}")))?;

        let integrity: String = conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(|e| AppError::storage(format!("Failed to run PRAGMA integrity_check: {e}")))?;

        let migration_version: i64 = conn
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::storage(format!("Failed to read migration version: {e}")))?;

        let mut tbl_stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
            .map_err(|e| AppError::storage(format!("Failed to query sqlite_master tables: {e}")))?;
        let tables: Vec<String> = tbl_stmt
            .query_map([], |r| r.get(0))
            .map_err(|e| AppError::storage(format!("Failed to list tables: {e}")))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::storage(format!("Failed to collect tables: {e}")))?;

        let mut idx_stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'index' AND name LIKE 'idx_%' ORDER BY name")
            .map_err(|e| AppError::storage(format!("Failed to query sqlite_master indexes: {e}")))?;
        let indexes: Vec<String> = idx_stmt
            .query_map([], |r| r.get(0))
            .map_err(|e| AppError::storage(format!("Failed to list indexes: {e}")))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| AppError::storage(format!("Failed to collect indexes: {e}")))?;

        for expected in EXPECTED_TABLES {
            if !tables.iter().any(|t| t == expected) {
                return Err(AppError::storage(format!(
                    "Missing expected SQLite table: {expected}"
                )));
            }
        }
        for expected in EXPECTED_INDEXES {
            if !indexes.iter().any(|i| i == expected) {
                return Err(AppError::storage(format!(
                    "Missing expected SQLite index: {expected}"
                )));
            }
        }

        if integrity.to_lowercase() != "ok" {
            return Err(AppError::storage(format!(
                "SQLite integrity_check failed: {integrity}"
            )));
        }

        Ok(DbVerificationSummary {
            db_path: self.db_path.to_string_lossy().to_string(),
            migration_version,
            table_count: tables.len(),
            index_count: indexes.len(),
            foreign_keys_enabled: fk_enabled == 1,
            journal_mode,
            integrity_ok: true,
            recovered_orphaned_turns,
        })
    }

    /// Flushes WAL into the main database cleanly during application shutdown.
    pub fn checkpoint_wal(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::storage("Database mutex poisoned during shutdown checkpoint"))?;
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(|e| AppError::storage(format!("Failed to checkpoint WAL: {e}")))?;
        Ok(())
    }

    /// Executes a read-only or transactional closure with direct connection access for tested repositories.
    pub fn with_connection<F, R>(&self, f: F) -> Result<R, AppError>
    where
        F: FnOnce(&mut Connection) -> Result<R, AppError>,
    {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::storage("Database mutex poisoned"))?;
        f(&mut conn)
    }
}

fn configure_connection(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA busy_timeout = 5000;",
    )
    .map_err(|e| AppError::storage(format!("Failed to configure SQLite PRAGMAs: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn migrates_verifies_tables_indexes_fks_checks_and_reopen_idempotency() {
        let dir = tempdir().expect("temp dir");
        let db_file = dir.path().join("arpcode_test.db");

        // 1. Fresh initialization & migration verification
        let (storage, summary) = StorageService::open_and_initialize(&db_file).expect("open db");
        assert_eq!(summary.migration_version, 4);
        assert_eq!(summary.table_count, 13);
        assert_eq!(summary.index_count, 8);
        assert!(summary.foreign_keys_enabled);
        assert_eq!(summary.journal_mode.to_lowercase(), "wal");
        assert!(summary.integrity_ok);
        assert_eq!(summary.recovered_orphaned_turns, 0);

        // 2. Verify provider_configs stores no credential/secret column and contains validation_status
        storage
            .with_connection(|conn| {
                let mut stmt = conn
                    .prepare("PRAGMA table_info(provider_configs)")
                    .map_err(|e| AppError::storage(e.to_string()))?;
                let cols: Vec<String> = stmt
                    .query_map([], |r| r.get(1))
                    .map_err(|e| AppError::storage(e.to_string()))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| AppError::storage(e.to_string()))?;
                assert!(!cols
                    .iter()
                    .any(|c| c.contains("secret") || c.contains("api_key")));
                assert!(cols.iter().any(|c| c == "keychain_ref"));
                assert!(cols.iter().any(|c| c == "validation_status"));
                Ok(())
            })
            .unwrap();

        // 3. Verify Foreign Key & CHECK constraints
        storage
            .with_connection(|conn| {
                let fk_err = conn.execute(
                    "INSERT INTO sessions (id, project_id, title, mode, provider_id, model_id, status, created_at, updated_at)
                     VALUES ('s1', 'missing_proj', 't', 'plan', 'fake', 'fake-1', 'ready', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                    [],
                );
                assert!(fk_err.is_err(), "FK constraint must reject missing project");

                conn.execute(
                    "INSERT INTO projects (id, display_name, selected_path, canonical_path, created_at, last_opened_at)
                     VALUES ('p1', 'demo', 'C:/demo', 'C:/demo', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                    [],
                ).unwrap();

                let check_err = conn.execute(
                    "INSERT INTO sessions (id, project_id, title, mode, provider_id, model_id, status, created_at, updated_at)
                     VALUES ('s_bad', 'p1', 't', 'invalid_mode', 'fake', 'fake-1', 'ready', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                    [],
                );
                assert!(check_err.is_err(), "CHECK constraint must reject invalid mode");

                // Insert valid working session + active turn + pending approval to test orphan recovery on reopen
                conn.execute(
                    "INSERT INTO sessions (id, project_id, title, mode, provider_id, model_id, status, created_at, updated_at)
                     VALUES ('s1', 'p1', 'Test Session', 'build', 'fake', 'fake-default', 'working', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                    [],
                ).unwrap();
                conn.execute(
                    "INSERT INTO turns (id, session_id, mode, provider_id, model_id, status, started_at)
                     VALUES ('t1', 's1', 'build', 'fake', 'fake-default', 'streaming', '2026-12-29T00:00:01Z')",
                    [],
                ).unwrap();
                conn.execute(
                    "INSERT INTO approvals (id, session_id, turn_id, action_kind, target_id, action_hash, payload_json, status, created_at)
                     VALUES ('a1', 's1', 't1', 'apply_patch', 'patch1', 'hash1', '{}', 'pending', '2026-12-29T00:00:02Z')",
                    [],
                ).unwrap();

                Ok(())
            })
            .unwrap();

        storage.checkpoint_wal().expect("WAL checkpoint");
        drop(storage);

        // 4. Reopen database: verify idempotent migration & orphan turn recovery
        let (reopened, summary2) =
            StorageService::open_and_initialize(&db_file).expect("reopen db");
        assert_eq!(summary2.migration_version, 4);
        assert_eq!(summary2.recovered_orphaned_turns, 1);

        reopened
            .with_connection(|conn| {
                let mig_count: i64 = conn
                    .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
                    .unwrap();
                assert_eq!(mig_count, 4, "reopening must not duplicate migrations");

                let turn_status: String = conn
                    .query_row("SELECT status FROM turns WHERE id = 't1'", [], |r| r.get(0))
                    .unwrap();
                assert_eq!(turn_status, "interrupted");

                let approval_status: String = conn
                    .query_row("SELECT status FROM approvals WHERE id = 'a1'", [], |r| {
                        r.get(0)
                    })
                    .unwrap();
                assert_eq!(approval_status, "cancelled");

                let session_status: String = conn
                    .query_row("SELECT status FROM sessions WHERE id = 's1'", [], |r| {
                        r.get(0)
                    })
                    .unwrap();
                assert_eq!(session_status, "interrupted");

                // Verify session delete cascades cleanly
                conn.execute("DELETE FROM sessions WHERE id = 's1'", [])
                    .unwrap();
                let remaining_turns: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM turns WHERE session_id = 's1'",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(remaining_turns, 0);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn checksum_mismatch_fails_safely() {
        let dir = tempdir().expect("temp dir");
        let db_file = dir.path().join("tampered.db");
        let (storage, _) = StorageService::open_and_initialize(&db_file).expect("open db");
        storage
            .with_connection(|conn| {
                conn.execute(
                    "UPDATE schema_migrations SET checksum = 'tampered_hash' WHERE version = 1",
                    [],
                )
                .unwrap();
                Ok(())
            })
            .unwrap();
        drop(storage);

        let err = StorageService::open_and_initialize(&db_file);
        assert!(err.is_err(), "tampered migration checksum must be rejected");
    }

    #[test]
    fn upgrades_v1_database_to_v2_preserving_existing_rows() {
        let dir = tempdir().expect("temp dir");
        let db_file = dir.path().join("upgrade_v1_v2.db");

        // Simulate existing Stage 3 v1 database before v2 migration existed
        {
            let conn = Connection::open(&db_file).unwrap();
            configure_connection(&conn).unwrap();
            let v1_sql = MIGRATIONS[0].2;
            let v1_hash = sha256_hex(v1_sql.as_bytes());
            conn.execute_batch(v1_sql).unwrap();
            conn.execute(
                "INSERT INTO schema_migrations (version, checksum, applied_at) VALUES (1, ?1, '2026-12-29T00:00:00Z')",
                params![v1_hash],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO projects (id, display_name, selected_path, canonical_path, created_at, last_opened_at)
                 VALUES ('p_existing', 'existing', 'C:/existing', 'C:/existing', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                [],
            )
            .unwrap();
        }

        let (upgraded, summary) = StorageService::open_and_initialize(&db_file).unwrap();
        assert_eq!(summary.migration_version, 4);
        assert!(summary.integrity_ok);

        upgraded
            .with_connection(|conn| {
                let count: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM projects WHERE id = 'p_existing'",
                        [],
                        |r| r.get(0),
                    )
                    .unwrap();
                assert_eq!(count, 1);
                Ok(())
            })
            .unwrap();
    }
}
