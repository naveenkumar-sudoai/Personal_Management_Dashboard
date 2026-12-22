//! SQLite connection ownership, pragmas, migration entry point and backups.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use pcc_core::{PccError, Result};
use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};

use crate::migrations;

/// A cloned handle to the application's single SQLite connection.
///
/// The connection is protected by a mutex so background tasks can safely share
/// the handle. All operations are short local transactions.
#[derive(Clone)]
pub struct Database {
    connection: Arc<Mutex<Connection>>,
    path: Option<PathBuf>,
}

impl fmt::Debug for Database {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Database")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// Result of a SQLite integrity check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntegrityReport {
    /// True only when SQLite returned exactly `ok`.
    pub ok: bool,
    /// Raw result rows from `PRAGMA integrity_check`.
    pub messages: Vec<String>,
}

impl Database {
    /// Open (or create) a database file and apply pending migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|error| {
                PccError::io("create database directory", parent.display(), error)
            })?;
        }

        let connection = Connection::open(&path)
            .map_err(|error| PccError::Database(format!("Open {}: {error}", path.display())))?;
        Self::initialize(connection, Some(path))
    }

    /// Open a temporary in-memory database. Used by tests and future previews.
    pub fn open_in_memory() -> Result<Self> {
        let connection = Connection::open_in_memory()
            .map_err(|error| PccError::Database(format!("Open in-memory database: {error}")))?;
        Self::initialize(connection, None)
    }

    fn initialize(connection: Connection, path: Option<PathBuf>) -> Result<Self> {
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|error| PccError::Database(format!("Set busy timeout: {error}")))?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(|error| PccError::Database(format!("Enable foreign keys: {error}")))?;

        if path.is_some() {
            // WAL improves concurrency for reads and a background backup
            // connection. In-memory databases cannot use WAL.
            connection
                .pragma_update(None, "journal_mode", "WAL")
                .map_err(|error| PccError::Database(format!("Enable WAL mode: {error}")))?;
            connection
                .pragma_update(None, "synchronous", "NORMAL")
                .map_err(|error| PccError::Database(format!("Set synchronous mode: {error}")))?;
        }

        let applied_version = migrations::apply(&connection)?;
        let latest = migrations::latest_version();
        if applied_version > latest {
            return Err(PccError::Database(format!(
                "This database schema version {applied_version} is newer than this build supports \
                 ({latest}). Update Personal Command Center instead of opening it with an older build."
            )));
        }

        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            path,
        })
    }

    /// Path of the database file, or `None` for an in-memory database.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Current highest applied schema version.
    pub fn schema_version(&self) -> Result<i64> {
        let connection = self.lock()?;
        connection
            .query_row(
                "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                [],
                |row| row.get(0),
            )
            .map_err(|error| PccError::Database(format!("Read schema version: {error}")))
    }

    /// Run SQLite's full integrity check.
    ///
    /// File-backed databases use a separate connection so the UI connection is
    /// not held for the duration of the scan. In-memory databases fall back to
    /// the shared connection.
    pub fn integrity_check(&self) -> Result<IntegrityReport> {
        if let Some(path) = &self.path {
            let connection = Connection::open(path).map_err(|error| {
                PccError::Database(format!(
                    "Open database for integrity check {}: {error}",
                    path.display()
                ))
            })?;
            connection
                .busy_timeout(Duration::from_secs(5))
                .map_err(|error| {
                    PccError::Database(format!("Set integrity-check busy timeout: {error}"))
                })?;
            return integrity_check_connection(&connection);
        }
        let connection = self.lock()?;
        integrity_check_connection(&connection)
    }

    /// Copy the live database to a new file atomically and verify the copy.
    ///
    /// The destination must not already exist. For file-backed databases a
    /// separate read connection is used so the UI connection is not held for the
    /// duration of the copy. The backup is first written to a `.partial` file,
    /// checked, and only then renamed into place.
    pub fn backup_to(&self, destination: &Path) -> Result<()> {
        if destination.exists() {
            return Err(PccError::conflict(format!(
                "Backup {} already exists; refusing to overwrite it.",
                destination.display()
            )));
        }
        let parent = destination.parent().ok_or_else(|| {
            PccError::validation(format!(
                "Backup destination {} has no parent directory.",
                destination.display()
            ))
        })?;
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|error| {
                PccError::io("create backup directory", parent.display(), error)
            })?;
        }

        let file_name = destination.file_name().ok_or_else(|| {
            PccError::validation(format!(
                "Backup destination {} has no file name.",
                destination.display()
            ))
        })?;
        let mut partial_name = file_name.to_os_string();
        partial_name.push(".partial");
        let partial = destination.with_file_name(partial_name);
        if partial.exists() {
            let _ = std::fs::remove_file(&partial);
        }

        let backup_result = (|| -> Result<()> {
            let mut destination_connection = Connection::open(&partial).map_err(|error| {
                PccError::Database(format!(
                    "Open backup destination {}: {error}",
                    partial.display()
                ))
            })?;

            if let Some(source_path) = &self.path {
                let source =
                    Connection::open_with_flags(source_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
                        .map_err(|error| {
                            PccError::Database(format!(
                                "Open database for backup {}: {error}",
                                source_path.display()
                            ))
                        })?;
                source
                    .busy_timeout(Duration::from_secs(5))
                    .map_err(|error| {
                        PccError::Database(format!("Set backup source busy timeout: {error}"))
                    })?;
                let backup =
                    Backup::new(&source, &mut destination_connection).map_err(|error| {
                        PccError::Database(format!("Start database backup: {error}"))
                    })?;
                backup
                    .run_to_completion(64, Duration::from_millis(5), None)
                    .map_err(|error| PccError::Database(format!("Copy database pages: {error}")))?;
            } else {
                let source = self.lock()?;
                let backup =
                    Backup::new(&source, &mut destination_connection).map_err(|error| {
                        PccError::Database(format!("Start database backup: {error}"))
                    })?;
                backup
                    .run_to_completion(64, Duration::from_millis(5), None)
                    .map_err(|error| PccError::Database(format!("Copy database pages: {error}")))?;
            }
            Ok(())
        })();

        if let Err(error) = backup_result {
            let _ = std::fs::remove_file(&partial);
            return Err(error);
        }

        let verified = (|| -> Result<()> {
            let connection = Connection::open(&partial).map_err(|error| {
                PccError::Database(format!(
                    "Open backup for verification {}: {error}",
                    partial.display()
                ))
            })?;
            let report = integrity_check_connection(&connection)?;
            if !report.ok {
                return Err(PccError::Database(format!(
                    "The newly created backup failed its integrity check: {}",
                    report.messages.join("; ")
                )));
            }
            Ok(())
        })();

        if let Err(error) = verified {
            let _ = std::fs::remove_file(&partial);
            return Err(error);
        }

        if destination.exists() {
            let _ = std::fs::remove_file(&partial);
            return Err(PccError::conflict(format!(
                "Backup {} appeared while it was being created; refusing to overwrite it.",
                destination.display()
            )));
        }

        if let Err(error) = std::fs::rename(&partial, destination) {
            let _ = std::fs::remove_file(&partial);
            return Err(PccError::io("publish backup", destination.display(), error));
        }
        Ok(())
    }

    pub(crate) fn with_connection<T>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T>,
    ) -> Result<T> {
        let mut connection = self.lock()?;
        operation(&mut connection)
    }

    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Connection>> {
        self.connection
            .lock()
            .map_err(|_| PccError::internal("The database connection lock was poisoned."))
    }
}

fn integrity_check_connection(connection: &Connection) -> Result<IntegrityReport> {
    let mut statement = connection
        .prepare("PRAGMA integrity_check")
        .map_err(|error| PccError::Database(format!("Prepare integrity check: {error}")))?;
    let messages = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| PccError::Database(format!("Start integrity check: {error}")))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| PccError::Database(format!("Read integrity check: {error}")))?;
    let ok = messages.len() == 1 && messages[0].eq_ignore_ascii_case("ok");
    Ok(IntegrityReport { ok, messages })
}
