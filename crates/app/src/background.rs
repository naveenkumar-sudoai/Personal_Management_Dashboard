//! Background backup and database-integrity workers.

use std::sync::mpsc;
use std::time::Duration;

use eframe::egui::Context;

use crate::app::PccApp;
use crate::backup;
use crate::state::{BackupJob, IntegrityJob, ToastKind, error_text, now_utc};

impl PccApp {
    pub(crate) fn start_backup(&mut self, ctx: &Context, announce: bool) {
        if self.backup_job.is_some() {
            self.toast(ToastKind::Info, "A backup is already running.");
            return;
        }
        let Some(workspace) = self.workspace.as_ref().ok() else {
            self.toast(ToastKind::Error, "The database is not available.");
            return;
        };
        let destination = backup::next_backup_path(&self.paths.backup_dir(), now_utc());
        let database = workspace.database.clone();
        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        let handle = std::thread::Builder::new()
            .name("pcc-backup".to_owned())
            .spawn(move || {
                let result = database
                    .backup_to(&destination)
                    .map(|()| crate::state::BackupOutcome { path: destination })
                    .map_err(error_text);
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        match handle {
            Ok(handle) => {
                self.backup_job = Some(BackupJob {
                    receiver,
                    handle: Some(handle),
                });
                if announce {
                    self.toast(ToastKind::Info, "Backup started.");
                }
            }
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not start the backup worker: {error}"),
            ),
        }
    }

    /// Start a backup from settings or the shell.
    pub(crate) fn start_backup_manual(&mut self, ctx: &Context) {
        self.start_backup(ctx, true);
    }

    /// Start an integrity check in the background.
    pub(crate) fn start_integrity_check(&mut self, ctx: &Context) {
        if self.integrity_job.is_some() {
            self.toast(ToastKind::Info, "An integrity check is already running.");
            return;
        }
        let Some(workspace) = self.workspace.as_ref().ok() else {
            self.toast(ToastKind::Error, "The database is not available.");
            return;
        };
        let database = workspace.database.clone();
        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        let handle = std::thread::Builder::new()
            .name("pcc-integrity".to_owned())
            .spawn(move || {
                let result = database.integrity_check().map_err(error_text);
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        match handle {
            Ok(handle) => {
                self.integrity_job = Some(IntegrityJob {
                    receiver,
                    handle: Some(handle),
                });
                self.toast(ToastKind::Info, "Checking database integrity…");
            }
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not start the integrity check: {error}"),
            ),
        }
    }

    pub(crate) fn poll_background_jobs(&mut self, ctx: &Context) {
        let backup_result = match self.backup_job.as_ref().map(|job| job.receiver.try_recv()) {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                Some(Err("The backup worker stopped unexpectedly.".to_owned()))
            }
            _ => None,
        };
        if let Some(result) = backup_result {
            if let Some(job) = self.backup_job.take()
                && let Some(handle) = job.handle
            {
                let _ = handle.join();
            }
            match result {
                Ok(outcome) => {
                    self.last_backup = backup::latest_backup(&self.paths.backup_dir());
                    self.toast(
                        ToastKind::Success,
                        format!(
                            "Backup created: {}",
                            outcome
                                .path
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "database backup".to_owned())
                        ),
                    );
                }
                Err(error) => {
                    self.toast(ToastKind::Error, format!("Backup failed: {error}"));
                }
            }
        } else if self.backup_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }

        let integrity_result = match self
            .integrity_job
            .as_ref()
            .map(|job| job.receiver.try_recv())
        {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => Some(Err(
                "The integrity-check worker stopped unexpectedly.".to_owned(),
            )),
            _ => None,
        };
        if let Some(result) = integrity_result {
            if let Some(job) = self.integrity_job.take()
                && let Some(handle) = job.handle
            {
                let _ = handle.join();
            }
            match &result {
                Ok(report) if report.ok => {
                    self.toast(ToastKind::Success, "Database integrity check passed.")
                }
                Ok(report) => self.toast(
                    ToastKind::Error,
                    format!(
                        "Database integrity check found problems: {}",
                        report.messages.join("; ")
                    ),
                ),
                Err(error) => self.toast(
                    ToastKind::Error,
                    format!("Database integrity check failed: {error}"),
                ),
            }
            self.last_integrity = Some(result);
        } else if self.integrity_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    pub(crate) fn schedule_automatic_backup(&mut self, ctx: &Context) {
        if !self.config.backup.auto_backup || self.workspace.is_err() {
            return;
        }
        if backup::automatic_backup_due(
            self.last_backup.as_ref(),
            self.config.backup.interval_hours,
        ) {
            self.start_backup(ctx, false);
        }
    }
}
