//! Backup file naming and discovery.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{DateTime, Utc};

use crate::state::BackupFileInfo;

/// Prefix for automatic and manual database backups.
pub(crate) const BACKUP_PREFIX: &str = "pcc-backup-";
/// Suffix for database backup files.
pub(crate) const BACKUP_SUFFIX: &str = ".sqlite3";

/// Choose a new backup path, avoiding overwriting an existing file.
pub(crate) fn next_backup_path(directory: &Path, now: DateTime<Utc>) -> PathBuf {
    let stamp = now.format("%Y%m%d-%H%M%S").to_string();
    let base = directory.join(format!("{BACKUP_PREFIX}{stamp}{BACKUP_SUFFIX}"));
    if !base.exists() {
        return base;
    }

    for sequence in 1..=9999 {
        let candidate = directory.join(format!("{BACKUP_PREFIX}{stamp}-{sequence}{BACKUP_SUFFIX}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    directory.join(format!(
        "{BACKUP_PREFIX}{stamp}-{}{BACKUP_SUFFIX}",
        std::process::id()
    ))
}

/// List valid-looking backup files, newest first.
pub(crate) fn list_backups(directory: &Path) -> Vec<BackupFileInfo> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut backups = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(BACKUP_PREFIX) || !name.ends_with(BACKUP_SUFFIX) {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        backups.push(BackupFileInfo {
            path: entry.path(),
            modified: metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            bytes: metadata.len(),
        });
    }
    backups.sort_by(|left, right| {
        right
            .modified
            .cmp(&left.modified)
            .then_with(|| right.path.cmp(&left.path))
    });
    backups
}

/// Find the most recently modified valid-looking backup file.
pub(crate) fn latest_backup(directory: &Path) -> Option<BackupFileInfo> {
    list_backups(directory).into_iter().next()
}

/// Whether an automatic backup is due.
pub(crate) fn automatic_backup_due(latest: Option<&BackupFileInfo>, interval_hours: u32) -> bool {
    let Some(latest) = latest else {
        return true;
    };
    let interval = std::time::Duration::from_secs(u64::from(interval_hours.max(1)) * 60 * 60);
    latest
        .modified
        .elapsed()
        .map(|elapsed| elapsed >= interval)
        .unwrap_or(false)
}

/// Human-readable size for settings.
pub(crate) fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    if bytes >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temporary_directory(name: &str) -> PathBuf {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).expect("create test directory");
        directory
    }

    #[test]
    fn backup_names_do_not_overwrite() {
        let directory = temporary_directory("backup-names");
        let now = DateTime::parse_from_rfc3339("2026-12-23T10:00:00Z")
            .expect("timestamp")
            .with_timezone(&Utc);
        let first = next_backup_path(&directory, now);
        fs::write(&first, b"placeholder").expect("create placeholder");
        let second = next_backup_path(&directory, now);
        assert_ne!(first, second);
        assert!(!second.exists());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn latest_backup_ignores_other_files() {
        let directory = temporary_directory("backup-discovery");
        assert!(latest_backup(&directory).is_none());
        fs::write(directory.join("notes.txt"), b"not a backup").expect("write notes");
        fs::write(directory.join("pcc-backup-old.sqlite3"), b"backup").expect("write backup");
        let latest = latest_backup(&directory).expect("latest backup");
        assert!(latest.path.ends_with("pcc-backup-old.sqlite3"));
        assert_eq!(latest.bytes, 6);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn backup_listing_is_sorted_newest_first() {
        let directory = temporary_directory("backup-list");
        fs::write(directory.join("notes.txt"), b"not a backup").expect("write notes");
        let old = directory.join("pcc-backup-oldest.sqlite3");
        let newer = directory.join("pcc-backup-newer.sqlite3");
        fs::write(&old, b"old").expect("write old backup");
        fs::write(&newer, b"newer").expect("write new backup");
        let old_time = SystemTime::now() - Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(&old)
            .expect("open old backup")
            .set_modified(old_time)
            .expect("set old backup time");
        let backups = list_backups(&directory);
        assert_eq!(backups.len(), 2);
        assert_eq!(backups[0].path, newer);
        assert_eq!(backups[1].path, old);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn automatic_backup_runs_when_no_backup_exists() {
        assert!(automatic_backup_due(None, 24));
    }

    #[test]
    fn automatic_backup_waits_for_interval() {
        let now = SystemTime::now();
        let backup = BackupFileInfo {
            path: PathBuf::from("pcc-backup-test.sqlite3"),
            modified: now - Duration::from_secs(25 * 60 * 60),
            bytes: 10,
        };
        assert!(automatic_backup_due(Some(&backup), 24));
        let recent = BackupFileInfo {
            modified: now,
            ..backup
        };
        assert!(!automatic_backup_due(Some(&recent), 24));
    }
}
