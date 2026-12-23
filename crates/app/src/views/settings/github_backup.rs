//! Settings card for the optional GitHub backup.

use chrono::{DateTime, Utc};
use eframe::egui::{self, DragValue, RichText, TextEdit, Ui};
use pcc_core::GitHubBackupSchedule;

use crate::app::PccApp;
use crate::formatting;
use crate::theme::Palette;
use crate::ui;

impl PccApp {
    pub(super) fn settings_github_backup(&mut self, ui: &mut Ui, palette: &Palette) {
        let _ = self.ensure_github_backup_token();
        let ctx = ui.ctx().clone();
        let mut changed = false;
        let mut backup_now = false;
        let mut save_token = false;
        let mut clear_token = false;
        let token_loaded = self.github_backup.token.is_some();
        let token_in_keyring = self.github_backup.token_in_keyring;
        let token_checked = self.github_backup.token_checked;
        let job_running = self.github_backup.job.is_some();
        let last_error = self.github_backup.last_error.clone();
        let next_run = self.next_github_backup_at();
        let last_success = parse_timestamp(&self.config.github_backup.last_success_at);

        super::settings_card(
            ui,
            palette,
            "☁",
            "GitHub backup",
            "Copy the complete local data export to your own GitHub repository. Each run replaces only the pcc-backup/ folder in one commit; other files are left alone. The token is stored in the OS keyring, never in config or exports. The schedule runs while PCC is open.",
            |ui| {
                ui.label(
                    RichText::new("Create a repository (a dedicated empty repo is easiest), then paste its owner/name or URL below. Use a classic token with repo scope, or a fine-grained token with Contents read/write for that repository.")
                        .size(10.5)
                        .color(palette.muted),
                );
                ui.add_space(6.0);
                ui::field_label(ui, palette, "Repository");
                changed |= ui
                    .add(
                        TextEdit::singleline(&mut self.config.github_backup.repository)
                            .hint_text("your-name/pcc-backup")
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
                ui.add_space(4.0);
                ui::field_label(ui, palette, "Branch");
                changed |= ui
                    .add(
                        TextEdit::singleline(&mut self.config.github_backup.branch)
                            .hint_text("main")
                            .desired_width(180.0),
                    )
                    .changed();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .checkbox(
                            &mut self.config.github_backup.enabled,
                            "Run the scheduled backup while PCC is open",
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Schedule").size(11.5).color(palette.muted));
                    let current = self.config.github_backup.schedule;
                    let mut schedule = current;
                    egui::ComboBox::from_id_salt("github_backup_schedule")
                        .selected_text(current.label())
                        .show_ui(ui, |ui| {
                            for option in GitHubBackupSchedule::ALL {
                                ui.selectable_value(&mut schedule, option, option.label());
                            }
                        });
                    if schedule != current {
                        self.config.github_backup.schedule = schedule;
                        changed = true;
                    }
                    if matches!(
                        self.config.github_backup.schedule,
                        GitHubBackupSchedule::Daily | GitHubBackupSchedule::Weekly
                    ) {
                        ui.label(RichText::new("at").size(11.5).color(palette.muted));
                        let mut hour = u32::from(self.config.github_backup.time_minute / 60);
                        let mut minute = u32::from(self.config.github_backup.time_minute % 60);
                        let hour_changed = ui
                            .add(DragValue::new(&mut hour).range(0..=23).suffix("h"))
                            .changed();
                        let minute_changed = ui
                            .add(DragValue::new(&mut minute).range(0..=59).suffix("m"))
                            .changed();
                        if hour_changed || minute_changed {
                            self.config.github_backup.time_minute =
                                u16::try_from(hour * 60 + minute).unwrap_or(0);
                            changed = true;
                        }
                    }
                    if self.config.github_backup.schedule == GitHubBackupSchedule::Weekly {
                        let current_day = self.config.github_backup.weekday;
                        let mut day = current_day;
                        egui::ComboBox::from_id_salt("github_backup_weekday")
                            .selected_text(weekday_name(current_day))
                            .show_ui(ui, |ui| {
                                for index in 0..=6u8 {
                                    ui.selectable_value(&mut day, index, weekday_name(index));
                                }
                            });
                        if day != current_day {
                            self.config.github_backup.weekday = day;
                            changed = true;
                        }
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Access token")
                        .size(11.5)
                        .color(palette.text)
                        .strong(),
                );
                if token_loaded {
                    if token_in_keyring {
                        ui::pill(
                            ui,
                            "Token saved in OS keyring",
                            palette.success,
                            palette.elevated,
                        );
                    } else {
                        ui::pill(
                            ui,
                            "Token is for this session only",
                            palette.amber,
                            palette.elevated,
                        );
                    }
                } else if token_checked {
                    ui.label(
                        RichText::new("No GitHub token saved.")
                            .size(11.0)
                            .color(palette.muted),
                    );
                }
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut self.github_backup.token_input)
                            .password(true)
                            .hint_text("ghp_… / github_pat_…")
                            .desired_width((ui.available_width() - 170.0).max(180.0)),
                    );
                    if ui::secondary_button(ui, "Save token").clicked() {
                        save_token = true;
                    }
                    if token_loaded && ui.small_button("Clear").clicked() {
                        clear_token = true;
                    }
                });
                ui.label(
                    RichText::new(
                        "The token is sent only to api.github.com for this backup. It is not written to config.toml, SQLite or the backup JSON.",
                    )
                    .size(10.0)
                    .color(palette.faint),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!job_running, egui::Button::new("Back up now"))
                        .clicked()
                    {
                        backup_now = true;
                    }
                    if job_running {
                        ui.spinner();
                        ui.label(
                            RichText::new("Uploading to GitHub…")
                                .size(11.5)
                                .color(palette.muted),
                        );
                    }
                    let repository = self.config.github_backup.repository.trim();
                    if !repository.is_empty()
                        && let Ok((owner, repo)) =
                            pcc_integrations::parse_github_repository(repository)
                    {
                        ui.hyperlink_to(
                            "Open repository",
                            format!("https://github.com/{owner}/{repo}"),
                        );
                    }
                });
                ui.add_space(6.0);
                if let Some(success) = last_success {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!(
                                "Last successful backup: {}",
                                formatting::local_timestamp(success)
                            ))
                            .size(11.0)
                            .color(palette.muted),
                        );
                        if let Ok((owner, repo)) = pcc_integrations::parse_github_repository(
                            &self.config.github_backup.repository,
                        ) && !self.config.github_backup.last_commit_sha.is_empty()
                        {
                            ui.hyperlink_to(
                                "View commit",
                                format!(
                                    "https://github.com/{owner}/{repo}/commit/{}",
                                    self.config.github_backup.last_commit_sha
                                ),
                            );
                        }
                    });
                }
                if let Some(next) = next_run {
                    ui.label(
                        RichText::new(format!(
                            "Next scheduled run: {}",
                            formatting::local_timestamp(next)
                        ))
                        .size(11.0)
                        .color(palette.muted),
                    );
                } else if self.config.github_backup.schedule == GitHubBackupSchedule::Manual {
                    ui.label(
                        RichText::new("Automatic schedule is manual; use Back up now.")
                            .size(11.0)
                            .color(palette.muted),
                    );
                }
                if let Some(error) = &last_error {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Last attempt failed: {error}"))
                            .size(11.0)
                            .color(palette.danger),
                    );
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "The repository receives pcc-backup/backup.json (all records and sanitized settings), pcc-backup/attachments.tar.gz when attachments exist, and pcc-backup/README.md. Restore into PCC is not automated yet; download the files and keep them with your backups.",
                    )
                    .size(10.0)
                    .color(palette.faint),
                );
            },
        );
        if changed {
            self.mark_config_dirty();
        }
        if save_token {
            self.save_github_backup_token();
        }
        if clear_token {
            self.clear_github_backup_token();
        }
        if backup_now {
            self.start_github_backup(&ctx);
        }
    }
}

fn parse_timestamp(value: &str) -> Option<DateTime<Utc>> {
    if value.trim().is_empty() {
        return None;
    }
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|value| value.with_timezone(&Utc))
}

fn weekday_name(index: u8) -> &'static str {
    match index.min(6) {
        0 => "Monday",
        1 => "Tuesday",
        2 => "Wednesday",
        3 => "Thursday",
        4 => "Friday",
        5 => "Saturday",
        _ => "Sunday",
    }
}
