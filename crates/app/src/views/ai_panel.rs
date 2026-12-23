//! The optional right-side assistant panel with explicit chat requests.

use eframe::egui::{
    self, Align, FontFamily, Key, KeyboardShortcut, Layout, Modifiers, RichText, ScrollArea,
    TextEdit, Ui,
};
use pcc_integrations::{AiProviderKind, AiRole, CredentialRequirement, endpoint_is_http};

use crate::app::PccApp;
use crate::ui;

impl PccApp {
    pub(crate) fn show_ai_panel(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let ctx = ui.ctx().clone();
        let context_name = self
            .current_module_definition()
            .map(|definition| definition.name)
            .unwrap_or("Personal Command Center");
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

        egui::Panel::right("pcc_ai_panel")
            .resizable(true)
            .default_size(380.0)
            .min_size(320.0)
            .max_size(520.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.card)
                    .stroke(egui::Stroke::new(1.0, palette.border))
                    .inner_margin(egui::Margin::symmetric(16, 16)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("OPTIONAL / COMMS")
                                .size(8.8)
                                .color(palette.accent)
                                .family(FontFamily::Monospace)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("✦  AI Assistant")
                                .size(15.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(format!("Context: {context_name}"))
                                .size(11.0)
                                .color(palette.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("✕").size(13.0).color(palette.muted),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Collapse assistant panel")
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);

                let scroll_height = (ui.available_height() - 200.0).max(150.0);
                ScrollArea::vertical()
                    .id_salt("ai_panel_scroll")
                    .auto_shrink([false, false])
                    .max_height(scroll_height)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if messages.is_empty() {
                            ui::card(&palette).show(ui, |ui| {
                                ui.label(
                                    RichText::new("Explicit chat")
                                        .size(12.0)
                                        .color(palette.text)
                                        .strong(),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    RichText::new(
                                        "Typed messages are sent when you press Send or Enter. A finished voice transcription is sent automatically. The assistant may call read-only local tools and may propose task changes; proposed changes are written only after you approve them. No request runs in the background.",
                                    )
                                    .size(11.0)
                                    .color(palette.muted),
                                );
                            });
                        }
                        for message in &messages {
                            ui.add_space(6.0);
                            let (label, color) = match message.role {
                                AiRole::User => ("You", palette.accent),
                                AiRole::Assistant => ("Assistant", palette.text),
                                AiRole::System => ("System", palette.muted),
                                AiRole::Tool => ("Local tool", palette.muted),
                            };
                            ui.label(
                                RichText::new(label)
                                    .size(10.5)
                                    .color(color)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(&message.content)
                                    .size(11.8)
                                    .color(if message.role == AiRole::User {
                                        palette.text
                                    } else {
                                        palette.muted
                                    }),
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
                                    .size(11.0)
                                    .color(palette.muted),
                                );
                            });
                        }
                        if let Some(error) = &error {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(error)
                                    .size(11.0)
                                    .color(palette.danger),
                            );
                        }
                        if let Some(error) = &voice_error {
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(error)
                                    .size(11.0)
                                    .color(palette.danger),
                            );
                        }
                        if !pending_writes.is_empty() {
                            ui.add_space(10.0);
                            ui::card(&palette).show(ui, |ui| {
                                ui.label(
                                    RichText::new("Confirmation required")
                                        .size(12.5)
                                        .color(palette.warning)
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(
                                        "The assistant proposed these changes. Nothing has been written yet.",
                                    )
                                    .size(11.0)
                                    .color(palette.muted),
                                );
                                ui.add_space(4.0);
                                for write in &pending_writes {
                                    ui.label(
                                        RichText::new(format!("• {}", write.preview))
                                            .size(12.0)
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
                        ui.add_space(12.0);
                        ui::section_label(ui, &palette, "Provider");
                        ui.label(
                            RichText::new(provider_name)
                                .size(12.0)
                                .color(palette.text),
                        );
                        if !model.trim().is_empty() {
                            ui.label(
                                RichText::new(format!("Model: {model}"))
                                    .size(10.5)
                                    .color(palette.muted),
                            );
                        }

                        if endpoint_has_secret {
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(
                                    "The endpoint field does not look like an http(s) URL. If it contains an API key, do not send it as a URL. Move it to saved credentials in AI settings.",
                                )
                                .size(11.0)
                                .color(palette.warning),
                            );
                            if ui::secondary_button(ui, "Move endpoint value to keyring").clicked() {
                                move_secret = true;
                            }
                        }

                        if provider != Some(AiProviderKind::Local) {
                            ui.add_space(8.0);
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
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(
                                "API keys are stored in your OS keyring and remain until you forget them. If the keyring is unavailable, a key still works for this session only. The endpoint is a provider URL, not your API key.",
                            )
                            .size(10.5)
                            .color(palette.muted),
                        );
                    });

                ui.add_space(4.0);
                ui.separator();
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .id_salt("ai_input_scroll")
                    .max_height(96.0)
                    .auto_shrink([false, true])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        let response = ui.add(
                            TextEdit::multiline(&mut self.ai_chat.input)
                                .hint_text("Ask the assistant…")
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)),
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
                ui.label(
                    RichText::new("Enter sends · Shift+Enter adds a new line")
                        .size(10.0)
                        .color(palette.muted),
                );
                ui.horizontal(|ui| {
                    let can_send = !busy
                        && pending_writes.is_empty()
                        && !voice_recording
                        && !voice_job
                        && !self.ai_chat.input.trim().is_empty()
                        && provider.is_some()
                        && provider != Some(AiProviderKind::Local)
                        && endpoint_is_url
                        && (!requires_key || key_loaded);
                    if submit_enter && can_send {
                        send = true;
                    }
                    if ui
                        .add_enabled(can_send, egui::Button::new("Send"))
                        .clicked()
                    {
                        send = true;
                    }
                    if ui::secondary_button(ui, "AI settings").clicked() {
                        open_settings = true;
                    }
                    if voice_recording {
                        if ui::secondary_button(ui, "Stop & transcribe").clicked() {
                            stop_voice = true;
                        }
                        if let Some(elapsed) = recording_elapsed {
                            ui.label(
                                RichText::new(format!(
                                    "Recording {}s / 120s",
                                    elapsed.as_secs()
                                ))
                                .size(10.5)
                                .color(palette.warning),
                            );
                        }
                    } else if voice_job {
                        ui.spinner();
                        ui.label(
                            RichText::new("Transcribing…")
                                .size(10.5)
                                .color(palette.muted),
                        );
                    } else if ui::secondary_button(ui, "Voice").on_hover_text(
                        "Record with the microphone; Stop sends the audio to DeepSeek ASR and auto-sends the transcript",
                    ).clicked() {
                        start_voice = true;
                    }
                    if busy {
                        ui.spinner();
                    }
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
    }
}
