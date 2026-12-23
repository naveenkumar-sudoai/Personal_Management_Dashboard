//! The optional right-side assistant drawer with explicit chat requests.

use eframe::egui::{
    self, Align, Key, KeyboardShortcut, Layout, Modifiers, RichText, ScrollArea, TextEdit, Ui,
};
use pcc_integrations::{AiProviderKind, AiRole, CredentialRequirement, endpoint_is_http};

use crate::app::PccApp;
use crate::ui;

impl PccApp {
    pub(crate) fn show_ai_panel(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let ctx = ui.ctx().clone();
        let provider = AiProviderKind::from_id(&self.config.ai.provider);
        let model = self.config.ai.model.clone();
        let key_loaded = self.ai_key_loaded();
        let endpoint_is_url = endpoint_is_http(&self.config.ai.endpoint);
        let endpoint_has_secret = !self.config.ai.endpoint.trim().is_empty() && !endpoint_is_url;
        let busy = self.ai_chat.busy;
        let tool_rounds = self.ai_chat.tool_rounds;
        let error = self.ai_chat.error.clone();
        let messages = self.ai_chat.messages.clone();
        let pending_writes = self.ai_chat.pending_writes.clone();
        let destructive_writes = pending_writes.iter().any(|write| write.destructive);
        let voice_recording = self.voice.recorder.is_some();
        let voice_job = self.voice.job.is_some();
        let voice_error = self.voice.error.clone();
        let recording_elapsed = self.recording_elapsed();
        let provider_name = provider
            .map(|kind| kind.descriptor().display_name)
            .unwrap_or("Unknown provider");
        let requires_key = provider.is_some_and(|kind| {
            kind.descriptor().credential_requirement == CredentialRequirement::Required
        });
        let (status_label, status_color) = if endpoint_has_secret {
            ("Check settings", palette.warning)
        } else if provider == Some(AiProviderKind::Local) {
            ("Not implemented", palette.muted)
        } else if provider.is_none() {
            ("Not configured", palette.warning)
        } else if key_loaded {
            ("Key loaded", palette.success)
        } else if requires_key {
            ("Key missing", palette.warning)
        } else {
            ("Ready", palette.success)
        };
        let status_text = format!("{provider_name} · {status_label}");

        let mut close = false;
        let mut open_settings = false;
        let mut send = false;
        let mut use_key = false;
        let mut forget_key = false;
        let mut move_secret = false;
        let mut approve_writes = false;
        let mut deny_writes = false;
        let mut start_voice = false;
        let mut stop_voice = false;
        let mut submit_enter = false;
        let mut quick_prompt: Option<&'static str> = None;

        egui::Panel::right("pcc_ai_panel")
            .resizable(true)
            .default_size(360.0)
            .min_size(320.0)
            .max_size(520.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.card)
                    .stroke(egui::Stroke::new(1.0, palette.border))
                    .inner_margin(egui::Margin::symmetric(16, 14)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui::icons::icon_badge(ui, &palette, "sparkles", 24.0);
                    ui.label(
                        RichText::new("Assistant")
                            .size(14.5)
                            .color(palette.strong)
                            .strong(),
                    );
                    ui::pill(ui, &status_text, status_color, palette.elevated);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::icon_button(
                            ui,
                            &palette,
                            "close",
                            "Collapse assistant drawer",
                            false,
                            true,
                        )
                        .clicked()
                        {
                            close = true;
                        }
                        ui.menu_button(
                            RichText::new("⚙").size(14.0).color(palette.muted),
                            |ui| {
                                ui.set_min_width(260.0);
                                ui.label(
                                    RichText::new("AI settings")
                                        .size(13.0)
                                        .color(palette.title)
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(format!("{provider_name} · {model}"))
                                        .size(10.5)
                                        .color(palette.muted),
                                );
                                ui.add_space(6.0);

                                if endpoint_has_secret {
                                    ui.label(
                                        RichText::new(
                                            "The endpoint contains a key-like value. Move it to saved credentials and reset the URL.",
                                        )
                                        .size(10.5)
                                        .color(palette.warning),
                                    );
                                    if ui::secondary_button(ui, "Move to keyring").clicked() {
                                        move_secret = true;
                                    }
                                    ui.add_space(4.0);
                                }

                                if provider != Some(AiProviderKind::Local) {
                                    if key_loaded {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new("API key loaded")
                                                    .size(11.0)
                                                    .color(palette.success),
                                            );
                                            if ui.small_button("Forget").clicked() {
                                                forget_key = true;
                                            }
                                        });
                                    } else {
                                        ui::field_label(ui, &palette, "API key");
                                        ui.add(
                                            TextEdit::singleline(&mut self.ai_chat.key_input)
                                                .hint_text("Paste key — stored in your OS keyring")
                                                .password(true)
                                                .desired_width(f32::INFINITY),
                                        );
                                        if ui::secondary_button(ui, "Save key").clicked() {
                                            use_key = true;
                                        }
                                    }
                                    ui.add_space(4.0);
                                }

                                ui.label(
                                    RichText::new(
                                        "Keys live in your OS keyring, never config.toml. If the keyring is unavailable, a key works for this session only.",
                                    )
                                    .size(9.5)
                                    .color(palette.faint),
                                );
                                ui.add_space(4.0);
                                if ui::secondary_button(ui, "Open full AI settings").clicked() {
                                    open_settings = true;
                                }
                            },
                        )
                        .response
                        .on_hover_text("AI settings");
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);

                let scroll_height = (ui.available_height() - 190.0).max(150.0);
                ScrollArea::vertical()
                    .id_salt("ai_panel_scroll")
                    .auto_shrink([false, false])
                    .max_height(scroll_height)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if messages.is_empty() {
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                                if ui::chip_button(ui, &palette, "Plan today").clicked() {
                                    quick_prompt = Some(
                                        "Plan today using my open tasks, due tasks, goals, and upcoming events.",
                                    );
                                }
                                if ui::chip_button(ui, &palette, "Summarize journal").clicked() {
                                    quick_prompt = Some(
                                        "Summarize my recent journal activity using journal titles and tags.",
                                    );
                                }
                                if ui::chip_button(ui, &palette, "Pantry check").clicked() {
                                    quick_prompt = Some(
                                        "Check my pantry for low-stock or soon-to-expire ingredients.",
                                    );
                                }
                            });
                        }
                        for message in &messages {
                            ui.add_space(8.0);
                            let (label, label_color, content_color) = match message.role {
                                AiRole::User => ("You", palette.faint, palette.text),
                                AiRole::Assistant => ("Assistant", palette.muted, palette.text),
                                AiRole::System => ("System", palette.faint, palette.faint),
                                AiRole::Tool => ("Local tool", palette.faint, palette.faint),
                            };
                            ui.label(
                                RichText::new(label)
                                    .size(9.5)
                                    .color(label_color)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(&message.content)
                                    .size(11.5)
                                    .color(content_color),
                            );
                        }
                        if busy {
                            ui.add_space(10.0);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(if tool_rounds > 0 {
                                        "Reading local data…"
                                    } else {
                                        "Waiting for the provider…"
                                    })
                                    .size(10.5)
                                    .color(palette.muted),
                                );
                            });
                        }
                        if let Some(error) = &error {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(error)
                                    .size(10.5)
                                    .color(palette.danger),
                            );
                        }
                        if let Some(error) = &voice_error {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(error)
                                    .size(10.5)
                                    .color(palette.danger),
                            );
                        }
                        if !pending_writes.is_empty() {
                            ui.add_space(10.0);
                            ui::card(&palette).show(ui, |ui| {
                                ui.label(
                                    RichText::new("Confirmation required")
                                        .size(12.0)
                                        .color(palette.warning)
                                        .strong(),
                                );
                                if destructive_writes {
                                    ui.label(
                                        RichText::new(
                                            "This preview includes destructive changes. They cannot be undone.",
                                        )
                                        .size(10.5)
                                        .color(palette.danger)
                                        .strong(),
                                    );
                                }
                                ui.label(
                                    RichText::new(
                                        "Nothing is written until you apply these changes.",
                                    )
                                    .size(10.5)
                                    .color(palette.muted),
                                );
                                ui.add_space(4.0);
                                for write in &pending_writes {
                                    ui.label(
                                        RichText::new(format!("• {}", write.preview))
                                            .size(11.0)
                                            .color(palette.text),
                                    );
                                }
                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    if ui::primary_button(ui, &palette, "Apply changes").clicked() {
                                        approve_writes = true;
                                    }
                                    if ui::secondary_button(ui, "Cancel").clicked() {
                                        deny_writes = true;
                                    }
                                });
                            });
                        }
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);

                let can_send = !busy
                    && pending_writes.is_empty()
                    && !voice_recording
                    && !voice_job
                    && !self.ai_chat.input.trim().is_empty()
                    && provider.is_some()
                    && provider != Some(AiProviderKind::Local)
                    && endpoint_is_url
                    && (!requires_key || key_loaded);

                egui::Frame::new()
                    .fill(palette.input_bg)
                    .stroke(egui::Stroke::new(1.0, palette.border))
                    .corner_radius(egui::CornerRadius::same(12))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ScrollArea::vertical()
                            .id_salt("ai_input_scroll")
                            .max_height(80.0)
                            .auto_shrink([false, true])
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                let response = ui.add(
                                    TextEdit::multiline(&mut self.ai_chat.input)
                                        .frame(egui::Frame::NONE)
                                        .hint_text("Ask the assistant…")
                                        .desired_rows(1)
                                        .desired_width(f32::INFINITY)
                                        .return_key(KeyboardShortcut::new(
                                            Modifiers::SHIFT,
                                            Key::Enter,
                                        )),
                                );
                                if response.has_focus()
                                    && ui.input(|input| {
                                        input.key_pressed(Key::Enter)
                                            && input.modifiers == Modifiers::NONE
                                    })
                                {
                                    submit_enter = true;
                                }
                            });
                        ui.horizontal(|ui| {
                            let helper = if voice_recording {
                                format!(
                                    "Recording {}s / 120s",
                                    recording_elapsed.map(|value| value.as_secs()).unwrap_or(0)
                                )
                            } else if voice_job {
                                "Transcribing…".to_owned()
                            } else {
                                "Enter sends · Shift+Enter newline".to_owned()
                            };
                            ui.label(
                                RichText::new(helper)
                                    .size(9.0)
                                    .color(if voice_recording {
                                        palette.warning
                                    } else {
                                        palette.faint
                                    }),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if busy {
                                    ui.spinner();
                                }
                                if submit_enter && can_send {
                                    send = true;
                                }
                                if ui::icon_button(
                                    ui,
                                    &palette,
                                    "➤",
                                    "Send (Enter)",
                                    can_send,
                                    can_send,
                                )
                                .clicked()
                                {
                                    send = true;
                                }
                                if voice_recording {
                                    if ui::icon_button(
                                        ui,
                                        &palette,
                                        "■",
                                        "Stop & transcribe",
                                        true,
                                        true,
                                    )
                                    .clicked()
                                    {
                                        stop_voice = true;
                                    }
                                } else if voice_job {
                                    ui.spinner();
                                } else if ui::icon_button(
                                    ui,
                                    &palette,
                                    "🎙",
                                    "Voice input",
                                    false,
                                    !busy && pending_writes.is_empty(),
                                )
                                .clicked()
                                {
                                    start_voice = true;
                                }
                            });
                        });
                    });
            });

        if voice_recording || voice_job {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
        if close {
            self.toggle_ai_panel();
        }
        if open_settings {
            self.navigate_to(pcc_core::SETTINGS_MODULE);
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
        if approve_writes {
            self.approve_ai_writes(&ctx);
        }
        if deny_writes {
            self.deny_ai_writes(&ctx);
        }
        if start_voice {
            self.start_voice_recording();
        }
        if stop_voice {
            self.stop_voice_recording(&ctx);
        }
        if send {
            self.send_ai_message(&ctx);
        }
        if let Some(prompt) = quick_prompt {
            self.ai_chat.input = prompt.to_owned();
            self.send_ai_message(&ctx);
        }
    }
}
