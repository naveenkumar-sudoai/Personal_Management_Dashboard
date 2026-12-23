//! Reminder CRUD, completion logging and notification sweeps.

use std::process::Command;
use std::time::{Duration, Instant};

use chrono::Local;
use eframe::egui::Context;
use pcc_life::{Reminder, ReminderDraft, ReminderId, ReminderLogDraft};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::reminder_editor::ReminderEditorState;
use crate::sound::SoundEffect;
use crate::state::{ToastKind, now_utc};

impl PccApp {
    pub(crate) fn ensure_reminders(&mut self) {
        if self.reminders.loaded_version == Some(self.data_version) {
            return;
        }
        let result = if let Ok(workspace) = &self.workspace {
            (|| -> pcc_core::Result<(Vec<Reminder>, Vec<pcc_life::ReminderLog>)> {
                let reminders = workspace.reminders.reminders()?;
                let mut logs = Vec::new();
                for reminder in &reminders {
                    logs.extend(workspace.reminders.logs(reminder.id)?);
                }
                logs.sort_by_key(|left| std::cmp::Reverse(left.completed_at));
                Ok((reminders, logs))
            })()
        } else {
            return;
        };
        match result {
            Ok((reminders, logs)) => {
                self.reminders.reminders = reminders;
                self.reminders.logs = logs;
                self.reminders.loaded_version = Some(self.data_version);
            }
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not load reminders: {error}"),
            ),
        }
    }

    pub(crate) fn open_new_reminder(&mut self) {
        self.reminder_editor = Some(ReminderEditorState::new(self.current_date));
    }

    pub(crate) fn open_reminder_editor(&mut self, reminder: &Reminder) {
        self.reminder_editor = Some(ReminderEditorState::from_reminder(
            reminder,
            self.current_date,
        ));
    }

    pub(crate) fn save_reminder_from_editor(&mut self, draft: ReminderDraft) {
        let id = self
            .reminder_editor
            .as_ref()
            .and_then(|editor| editor.reminder_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            match id {
                Some(id) => workspace.reminders.update_reminder(id, draft, now_utc()),
                None => workspace.reminders.create_reminder(draft, now_utc()),
            }
        };
        match result {
            Ok(reminder) => {
                self.reminder_editor = None;
                self.invalidate_data();
                self.play_sound(SoundEffect::Success);
                self.toast(
                    ToastKind::Success,
                    format!("Reminder '{}' saved.", reminder.title),
                );
            }
            Err(error) => {
                if let Some(editor) = &mut self.reminder_editor {
                    editor.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_reminder(&mut self, reminder: &Reminder) {
        self.confirm = Some(ConfirmDialog::delete_reminder(reminder));
    }

    pub(crate) fn delete_reminder(&mut self, id: ReminderId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.reminders.delete_reminder(id)
        };
        match result {
            Ok(()) => {
                self.invalidate_data();
                self.toast(ToastKind::Success, "Reminder deleted.");
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn set_reminder_enabled(&mut self, id: ReminderId, enabled: bool) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.reminders.set_enabled(id, enabled, now_utc())
        };
        match result {
            Ok(_) => self.invalidate_data(),
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn complete_reminder(&mut self, id: ReminderId) {
        let today = self.current_date;
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.reminders.log_completion(
                id,
                ReminderLogDraft {
                    log_date: today,
                    note: String::new(),
                },
                now_utc(),
            )
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                self.play_sound(SoundEffect::Success);
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn undo_reminder(&mut self, id: ReminderId) {
        let today = self.current_date;
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.reminders.clear_completion(id, today)
        };
        match result {
            Ok(()) => self.invalidate_data(),
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn open_reminder_target(&mut self, module: &str) {
        self.navigate_to(module);
    }

    /// Fire due reminders once per local date. Notifications appear while the
    /// application is running; the reminders module independently records the
    /// completion history.
    pub(crate) fn check_reminders(&mut self, _ctx: &Context) {
        if let Some(last) = self.reminders.last_check
            && last.elapsed() < Duration::from_secs(20)
        {
            return;
        }
        self.reminders.last_check = Some(Instant::now());
        self.ensure_reminders();
        let now = Local::now();
        let today = now.date_naive();
        let naive_now = now.naive_local();
        let due: Vec<Reminder> = self
            .reminders
            .reminders
            .iter()
            .filter(|reminder| {
                reminder.is_due_at(naive_now)
                    && reminder.last_notified_on != Some(today)
                    && !self
                        .reminders
                        .logs
                        .iter()
                        .any(|log| log.reminder_id == reminder.id && log.log_date == today)
            })
            .cloned()
            .collect();
        if due.is_empty() {
            return;
        }
        for reminder in &due {
            if let Ok(workspace) = &self.workspace {
                let _ = workspace
                    .reminders
                    .mark_notified(reminder.id, today, now_utc());
            }
            if let Some(cached) = self
                .reminders
                .reminders
                .iter_mut()
                .find(|cached| cached.id == reminder.id)
            {
                cached.last_notified_on = Some(today);
            }
            desktop_notification("Personal Command Center", &reminder.title);
        }
        self.play_sound(SoundEffect::Reminder);
        let titles = due
            .iter()
            .take(2)
            .map(|reminder| reminder.title.as_str())
            .collect::<Vec<_>>()
            .join(" · ");
        self.toast(
            ToastKind::Info,
            if due.len() > 2 {
                format!("{} · +{} more", titles, due.len() - 2)
            } else {
                titles
            },
        );
    }
}

/// Send a best-effort desktop notification through the user's notification
/// daemon. Missing `notify-send` is harmless; the in-app toast still appears.
pub(crate) fn desktop_notification(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args([
            "--app-name",
            "Personal Command Center",
            "--icon",
            "appointment-soon",
            title,
            body,
        ])
        .spawn();
}
