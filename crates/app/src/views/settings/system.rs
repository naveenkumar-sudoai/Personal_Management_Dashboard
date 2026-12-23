//! AI, startup and local-data settings.

use chrono::{DateTime, Utc};
use eframe::egui::{self, Checkbox, ComboBox, DragValue, RichText, TextEdit, Ui};
use pcc_integrations::{AiProviderKind, AutostartService, AutostartStatus};

use super::settings_card;
use crate::app::PccApp;
use crate::backup;
use crate::confirm::ConfirmDialog;
use crate::formatting;
use crate::state::BackupFileInfo;
use crate::theme::Palette;
use crate::ui;

impl PccApp {
    pub(super) fn settings_ai(&mut self, ui: &mut Ui, palette: &Palette) {
        let previous_provider = self.config.ai.provider.clone();
        let mut changed = false;
        let mut use_key = false;
        let mut forget_key = false;
        let mut move_secret = false;
        let endpoint_suspicious = !self.config.ai.endpoint.trim().is_empty()
            && !pcc_integrations::endpoint_is_http(&self.config.ai.endpoint);
        let key_loaded = self.ai_key_loaded();
        let provider_is_local = self.config.ai.provider == AiProviderKind::Local.id();

        settings_card(
            ui,
            palette,
            "✦",
            "AI Assistant",
            "Optional and explicit. Typed chat and AI read tools run after Send or Enter. App write and delete operations require an approval preview. Voice uses DeepSeek ASR on Stop and sends the transcript automatically.",
            |ui| {
                ui.label(
                    RichText::new(
                        "Provider and model preferences are saved in config.toml. API keys are stored in your OS keyring, never in config.toml.",
                    )
                    .size(11.5)
                    .color(palette.muted),
                );
                ui.add_space(8.0);

                ui::field_label(ui, palette, "Provider");
                let selected = AiProviderKind::from_id(&self.config.ai.provider)
                    .map(|kind| kind.descriptor().display_name)
                    .unwrap_or("Unknown provider");
                ComboBox::from_id_salt("settings_ai_provider")
                    .selected_text(selected)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for kind in AiProviderKind::ALL {
                            changed |= ui
                                .selectable_value(
                                    &mut self.config.ai.provider,
                                    kind.id().to_owned(),
                                    kind.descriptor().display_name,
                                )
                                .clicked();
                        }
                    });

                if AiProviderKind::from_id(&self.config.ai.provider).is_none() {
                    ui.label(
                        RichText::new(
                            "This provider id is not known to the current build. Choose one of \
                             the listed providers.",
                        )
                        .size(11.5)
                        .color(palette.warning),
                    );
                }

                ui.add_space(8.0);
                ui.columns(2, |columns| {
                    columns[0].vertical(|ui| {
                        ui::field_label(ui, palette, "Endpoint URL");
                        let response = ui.add(
                            TextEdit::singleline(&mut self.config.ai.endpoint)
                                .hint_text("https://api.deepseek.com")
                                .password(endpoint_suspicious)
                                .desired_width(f32::INFINITY),
                        );
                        changed |= response.changed();
                    });
                    columns[1].vertical(|ui| {
                        ui::field_label(ui, palette, "Model");
                        let response = ui.add(
                            TextEdit::singleline(&mut self.config.ai.model)
                                .hint_text("Model id")
                                .desired_width(f32::INFINITY),
                        );
                        changed |= response.changed();
                    });
                });
                if endpoint_suspicious {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(
                            "The endpoint field is not an http(s) URL and is being masked. If it contains an API key, move it to saved credentials and reset the endpoint. Keys do not belong in config.toml.",
                        )
                        .size(11.0)
                        .color(palette.warning),
                    );
                    if ui::secondary_button(ui, "Move to saved key and reset endpoint").clicked() {
                        move_secret = true;
                    }
                } else {
                    ui.label(
                        RichText::new(
                            "Use the provider's base URL. Real AI chat requests must be explicitly sent from the assistant panel.",
                        )
                        .size(10.5)
                        .color(palette.muted),
                    );
                }

                if !provider_is_local {
                    ui.add_space(10.0);
                    ui::field_label(ui, palette, "Session API key");
                    if key_loaded {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("API key loaded")
                                    .size(11.5)
                                    .color(palette.success),
                            );
                            if ui.small_button("Forget").clicked() {
                                forget_key = true;
                            }
                        });
                    } else {
                        ui.add(
                            TextEdit::singleline(&mut self.ai_chat.key_input)
                                .hint_text("Paste the key — stored in your OS keyring")
                                .password(true)
                                .desired_width(360.0),
                        );
                        if ui::secondary_button(ui, "Save key").clicked() {
                            use_key = true;
                        }
                    }
                    ui.label(
                        RichText::new(
                            "Session credentials disappear when the app closes. If the key belongs in the operating-system credential manager, that adapter is still a future enhancement.",
                        )
                        .size(10.5)
                        .color(palette.muted),
                    );
                }
                if let Some(error) = &self.ai_chat.error {
                    ui.add_space(6.0);
                    ui.label(RichText::new(error).size(11.0).color(palette.danger));
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "No request runs automatically or in the background. The assistant can read local data and propose changes across tasks, goals, calendar, journal, projects, timer, wellness, kitchen, meal plan, supplements, shopping and inventory. Every write or delete requires your approval.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
            },
        );

        if self.config.ai.provider != previous_provider {
            let old_provider = AiProviderKind::from_id(&previous_provider);
            let new_provider = AiProviderKind::from_id(&self.config.ai.provider);
            let old_endpoint = old_provider.and_then(|kind| kind.descriptor().default_endpoint);
            if self.config.ai.endpoint.trim().is_empty()
                || old_endpoint == Some(self.config.ai.endpoint.as_str())
            {
                self.config.ai.endpoint = new_provider
                    .and_then(|kind| kind.descriptor().default_endpoint)
                    .unwrap_or_default()
                    .to_owned();
            }
            let old_model = old_provider.and_then(|kind| kind.descriptor().default_model);
            if self.config.ai.model.trim().is_empty()
                || old_model == Some(self.config.ai.model.as_str())
            {
                self.config.ai.model = new_provider
                    .and_then(|kind| kind.descriptor().default_model)
                    .unwrap_or_default()
                    .to_owned();
            }
            changed = true;
        }

        if use_key {
            self.store_ai_key();
        }
        if forget_key {
            self.forget_ai_key();
        }
        if move_secret {
            self.move_endpoint_secret_to_session();
        }
        if changed {
            self.mark_config_dirty();
        }
    }

    pub(super) fn settings_startup(&mut self, ui: &mut Ui, palette: &Palette) {
        let startup_status = self.startup_status.clone();
        let service_error = self.startup_service.as_ref().err().cloned();
        let saved_preference = self.config.startup.launch_at_login;
        let startup_error = self.startup_error.clone();
        let actual_enabled = matches!(&startup_status, Ok(AutostartStatus::Enabled));
        let unmanaged = matches!(&startup_status, Ok(AutostartStatus::Unmanaged));
        let can_inspect = startup_status.is_ok();
        let can_toggle = service_error.is_none() && can_inspect && !unmanaged;
        let mut desired = if can_inspect {
            actual_enabled
        } else {
            saved_preference
        };
        let mut request_change = None;

        let status_text = match &startup_status {
            Ok(AutostartStatus::Enabled) => {
                "Personal Command Center has its own autostart entry and will launch at login."
                    .to_owned()
            }
            Ok(AutostartStatus::Absent) => {
                "No application-owned autostart entry exists.".to_owned()
            }
            Ok(AutostartStatus::Unmanaged) => {
                "A file with the application's autostart name exists, but it is not managed by \
                 Personal Command Center. It was left untouched."
                    .to_owned()
            }
            Err(error) => format!("Could not inspect the autostart directory: {error}"),
        };
        let entry_path = self
            .startup_service
            .as_ref()
            .ok()
            .map(|service| service.entry_path());
        let snippet = self
            .install_layout
            .as_ref()
            .map(|layout| layout.current_executable())
            .or_else(|| std::env::current_exe().ok())
            .map(|executable| AutostartService::hyprland_snippet(&executable));
        let mismatch = can_inspect && saved_preference != actual_enabled;

        settings_card(
            ui,
            palette,
            "⚙",
            "Startup",
            "Opt-in only. The application manages a single application-owned XDG autostart entry and never edits unrelated startup files.",
            |ui| {
                let response = ui
                    .add_enabled(
                        can_toggle,
                        Checkbox::new(
                            &mut desired,
                            "Launch Personal Command Center automatically at login",
                        ),
                    )
                    .on_hover_text(if unmanaged {
                        "The existing file is not managed by this application."
                    } else {
                        "Uses an application-owned XDG autostart desktop entry"
                    });
                if response.changed() {
                    request_change = Some(desired);
                }
                ui.add_space(4.0);
                ui.label(RichText::new(status_text).size(11.5).color(if unmanaged {
                    palette.warning
                } else {
                    palette.muted
                }));
                if let Some(path) = &entry_path {
                    ui.label(
                        RichText::new(format!("Managed entry: {}", path.to_string_lossy()))
                            .size(10.5)
                            .color(palette.muted),
                    );
                }
                if let Some(error) = &service_error {
                    ui.label(RichText::new(error).size(11.0).color(palette.danger));
                }
                if let Some(error) = &startup_error {
                    ui.label(RichText::new(error).size(11.0).color(palette.danger));
                }
                if mismatch {
                    ui.label(
                        RichText::new(
                            "The saved preference and the actual autostart entry currently \
                             differ. Toggling the option applies the choice explicitly.",
                        )
                        .size(10.5)
                        .color(palette.warning),
                    );
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui::field_label(ui, palette, "Hyprland snippet");
                ui.label(
                    RichText::new(
                        "For Hyprland, copy this into your own configuration manually. Personal \
                         Command Center does not edit Hyprland files.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
                ui.add_space(4.0);
                match &snippet {
                    Some(snippet) => {
                        egui::Frame::new()
                            .fill(palette.input_bg)
                            .stroke(egui::Stroke::new(1.0, palette.border))
                            .corner_radius(egui::CornerRadius::same(7))
                            .inner_margin(egui::Margin::symmetric(9, 7))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(snippet)
                                        .monospace()
                                        .size(11.0)
                                        .color(palette.text),
                                );
                            });
                        if ui.small_button("Copy snippet").clicked() {
                            ui.ctx().copy_text(snippet.clone());
                        }
                    }
                    None => {
                        ui.label(
                            RichText::new(
                                "Could not resolve the application executable for the snippet.",
                            )
                            .size(11.0)
                            .color(palette.danger),
                        );
                    }
                }
            },
        );

        if let Some(enabled) = request_change {
            self.set_startup_enabled(enabled);
        }
    }

    pub(super) fn settings_data(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut changed = false;
        let mut request_backup = false;
        let mut request_integrity = false;
        let mut request_restore: Option<BackupFileInfo> = None;
        let mut request_export = false;
        let export_running = self.data_export_job.is_some();
        let ctx = ui.ctx().clone();
        let paths = self.paths.clone();
        let backup_running = self.backup_job.is_some();
        let integrity_running = self.integrity_job.is_some();
        let latest_backup = self.last_backup.clone();
        let backups = backup::list_backups(&paths.backup_dir());
        let last_integrity = self.last_integrity.clone();

        settings_card(
            ui,
            palette,
            "▣",
            "Data and backups",
            "Your database, attachments and backups live under the application's own data directory. No cloud account is involved.",
            |ui| {
                copyable_path(
                    ui,
                    palette,
                    "Configuration file",
                    &paths.config_file().to_string_lossy(),
                );
                copyable_path(
                    ui,
                    palette,
                    "Database",
                    &paths.database_file().to_string_lossy(),
                );
                copyable_path(
                    ui,
                    palette,
                    "Backups",
                    &paths.backup_dir().to_string_lossy(),
                );
                copyable_path(
                    ui,
                    palette,
                    "Managed attachments",
                    &paths.attachments_dir().to_string_lossy(),
                );

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);

                let auto_response = ui.add(Checkbox::new(
                    &mut self.config.backup.auto_backup,
                    "Create an automatic backup during startup when one is due",
                ));
                changed |= auto_response.changed();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Minimum interval")
                            .size(12.0)
                            .color(palette.muted),
                    );
                    let response = ui.add(
                        DragValue::new(&mut self.config.backup.interval_hours)
                            .range(1..=720)
                            .suffix(" hours"),
                    );
                    changed |= response.changed();
                });
                ui.label(
                    RichText::new(
                        "A backup is copied through SQLite's backup API, written to a partial file, \
                         integrity-checked, and only then published. Existing backups are never \
                         overwritten.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!backup_running, egui::Button::new("Back up now"))
                        .clicked()
                    {
                        request_backup = true;
                    }
                    if backup_running {
                        ui.spinner();
                        ui.label(
                            RichText::new("Backup in progress…")
                                .size(11.5)
                                .color(palette.muted),
                        );
                    }
                });

                match &latest_backup {
                    Some(info) => {
                        let modified: DateTime<Utc> = info.modified.into();
                        ui.label(
                            RichText::new(format!(
                                "Latest backup: {} · {} · {}",
                                info.path
                                    .file_name()
                                    .map(|name| name.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| "backup".to_owned()),
                                formatting::local_timestamp(modified),
                                backup::format_bytes(info.bytes)
                            ))
                            .size(10.5)
                            .color(palette.muted),
                        )
                        .on_hover_text(info.path.to_string_lossy());
                    }
                    None => {
                        ui.label(
                            RichText::new("No backup has been created yet.")
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                }

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !integrity_running,
                            egui::Button::new("Check database integrity"),
                        )
                        .clicked()
                    {
                        request_integrity = true;
                    }
                    if integrity_running {
                        ui.spinner();
                        ui.label(RichText::new("Checking…").size(11.5).color(palette.muted));
                    }
                });
                match &last_integrity {
                    Some(Ok(report)) if report.ok => {
                        ui.label(
                            RichText::new("Last integrity check: passed")
                                .size(10.5)
                                .color(palette.success),
                        );
                    }
                    Some(Ok(report)) => {
                        ui.label(
                            RichText::new(format!(
                                "Last integrity check reported: {}",
                                report.messages.join("; ")
                            ))
                            .size(10.5)
                            .color(palette.danger),
                        );
                    }
                    Some(Err(error)) => {
                        ui.label(
                            RichText::new(format!("Last integrity check failed: {error}"))
                                .size(10.5)
                                .color(palette.danger),
                        );
                    }
                    None => {
                        ui.label(
                            RichText::new("No integrity check has been run in this session.")
                                .size(10.5)
                                .color(palette.muted),
                        );
                    }
                }

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Full data export")
                        .size(12.5)
                        .color(palette.text),
                );
                ui.label(
                    RichText::new(
                        "Write every local record to one JSON file under the application's exports directory. API keys stay in the OS keyring and are not included; listed attachments must be copied separately.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
                ui.add_space(4.0);
                copyable_path(
                    ui,
                    palette,
                    "Export directory",
                    &paths.full_export_dir().to_string_lossy(),
                );
                if let Some(path) = &self.last_data_export {
                    copyable_path(ui, palette, "Last export", &path.to_string_lossy());
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!export_running, egui::Button::new("Export all data (JSON)"))
                        .clicked()
                    {
                        request_export = true;
                    }
                    if export_running {
                        ui.spinner();
                        ui.label(RichText::new("Exporting…").size(11.5).color(palette.muted));
                    }
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Restore a backup")
                        .size(12.5)
                        .color(palette.text),
                );
                ui.label(
                    RichText::new(
                        "A restore first creates a safety copy of the current database. \
                         Configuration, backups and attachments are not changed. The app \
                         reloads its views with the restored data.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
                if backups.is_empty() {
                    ui.label(
                        RichText::new("No backups are available to restore.")
                            .size(11.0)
                            .color(palette.muted),
                    );
                } else {
                    ui.add_space(4.0);
                    for info in backups.iter().take(8) {
                        let modified: DateTime<Utc> = info.modified.into();
                        ui.horizontal(|ui| {
                            let name = info
                                .path
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_else(|| "backup".to_owned());
                            ui.label(RichText::new(name).monospace().size(10.5))
                                .on_hover_text(info.path.to_string_lossy());
                            ui.label(
                                RichText::new(format!(
                                    "{} · {}",
                                    formatting::local_timestamp(modified),
                                    backup::format_bytes(info.bytes)
                                ))
                                .size(10.0)
                                .color(palette.muted),
                            );
                            if ui
                                .add_enabled(
                                    !backup_running && !integrity_running,
                                    egui::Button::new("Restore"),
                                )
                                .clicked()
                            {
                                request_restore = Some(info.clone());
                            }
                        });
                    }
                    if backups.len() > 8 {
                        ui.label(
                            RichText::new(format!(
                                "Showing the newest 8 of {} backups. Every backup file remains in the backups directory.",
                                backups.len()
                            ))
                            .size(10.0)
                            .color(palette.muted),
                        );
                    }
                }
            },
        );

        if changed {
            self.mark_config_dirty();
        }
        if request_backup {
            self.start_backup_manual(&ctx);
        }
        if request_export {
            let _ = self.export_all_data(&ctx);
        }
        if request_integrity {
            self.start_integrity_check(&ctx);
        }
        if let Some(info) = request_restore {
            if backup_running || integrity_running {
                self.toast(
                    crate::state::ToastKind::Info,
                    "Wait for the current backup or integrity check before restoring.",
                );
            } else {
                self.confirm = Some(ConfirmDialog::restore_backup(&info));
            }
        }
    }
}

fn copyable_path(ui: &mut Ui, palette: &Palette, label: &str, value: &str) {
    ui::field_label(ui, palette, label);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(value)
                .monospace()
                .size(10.5)
                .color(palette.text),
        );
        if ui.small_button("Copy").clicked() {
            ui.ctx().copy_text(value.to_owned());
        }
    });
    ui.add_space(4.0);
}
