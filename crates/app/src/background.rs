//! Background backup and database-integrity workers.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use eframe::egui::{self, Context};
use pcc_core::HOME_MODULE;

use crate::app::PccApp;
use crate::backup;
use crate::sound::SoundEffect;
use crate::state::{
    BackupJob, IntegrityJob, RestoreJob, RestoreOutcome, ToastKind, error_text, now_utc,
};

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

    /// Start an explicit, confirmed restore. The worker holds the live database
    /// lock; the app hides database-backed views until it finishes.
    pub(crate) fn start_restore_backup(&mut self, ctx: &Context, backup_path: PathBuf) {
        if self.restore_job.is_some() {
            self.toast(ToastKind::Info, "A restore is already running.");
            return;
        }
        if self.backup_job.is_some() || self.integrity_job.is_some() {
            self.toast(
                ToastKind::Info,
                "Wait for the current backup or integrity check before restoring.",
            );
            return;
        }
        let Some(workspace) = self.workspace.as_ref().ok() else {
            self.toast(ToastKind::Error, "The database is not available.");
            return;
        };
        let safety = backup::next_backup_path(&self.paths.backup_dir(), now_utc());
        let database = workspace.database.clone();
        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        let safety_for_error = safety.clone();
        let handle = std::thread::Builder::new()
            .name("pcc-restore".to_owned())
            .spawn(move || {
                let result = database
                    .restore_from_backup(&backup_path, &safety)
                    .map(|()| RestoreOutcome {
                        restored_from: backup_path,
                        safety_backup: safety,
                    })
                    .map_err(|error| {
                        if safety_for_error.exists() {
                            format!("{error} Safety backup: {}", safety_for_error.display())
                        } else {
                            error.to_string()
                        }
                    });
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        match handle {
            Ok(handle) => {
                self.restore_job = Some(RestoreJob {
                    receiver,
                    handle: Some(handle),
                });
                self.toast(
                    ToastKind::Info,
                    "Restoring database. A safety copy of the current database is being created…",
                );
            }
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not start the restore worker: {error}"),
            ),
        }
    }

    /// Render a full-window progress screen while a restore owns the database.
    pub(crate) fn show_restore_screen(&mut self, ui: &mut egui::Ui) {
        let palette = self.palette();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(120.0);
                ui.spinner();
                ui.add_space(14.0);
                ui.heading("Restoring database");
                ui.label(
                    eframe::egui::RichText::new(
                        "A safety copy is created first. PCC will reload the restored data when this finishes.",
                    )
                    .size(12.0)
                    .color(palette.muted),
                );
                ui.add_space(8.0);
                ui.label(
                    eframe::egui::RichText::new(
                        "Keep the application open until the restore completes.",
                    )
                    .size(11.0)
                    .color(palette.warning),
                );
            });
        });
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
                    self.play_sound(SoundEffect::Success);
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

        let restore_result = match self.restore_job.as_ref().map(|job| job.receiver.try_recv()) {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                Some(Err("The restore worker stopped unexpectedly.".to_owned()))
            }
            _ => None,
        };
        if let Some(result) = restore_result {
            if let Some(job) = self.restore_job.take()
                && let Some(handle) = job.handle
            {
                let _ = handle.join();
            }
            match result {
                Ok(outcome) => {
                    self.close_other_modals();
                    self.navigate_to(HOME_MODULE);
                    self.invalidate_data();
                    self.last_backup = backup::latest_backup(&self.paths.backup_dir());
                    self.toast(
                        ToastKind::Success,
                        format!(
                            "Restored from {}. Safety backup: {}",
                            outcome
                                .restored_from
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "backup".to_owned()),
                            outcome.safety_backup.display()
                        ),
                    );
                }
                Err(error) => {
                    self.close_other_modals();
                    self.invalidate_data();
                    self.toast(ToastKind::Error, format!("Restore failed: {error}"));
                }
            }
        } else if self.restore_job.is_some() {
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
