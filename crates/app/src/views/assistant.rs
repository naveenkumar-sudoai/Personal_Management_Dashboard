//! The AI Assistant module page.

use eframe::egui::{self, RichText, ScrollArea, Ui};
use pcc_core::SETTINGS_MODULE;
use pcc_integrations::AiProviderKind;

use crate::app::PccApp;
use crate::ui;

impl PccApp {
    pub(crate) fn assistant_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let panel_open = self.config.ai.panel_open;
        let provider = AiProviderKind::from_id(&self.config.ai.provider);
        let model = self.config.ai.model.clone();
        let mut toggle_panel = false;
        let mut open_settings = false;

        ScrollArea::vertical()
            .id_salt("assistant_module_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui::icons::icon_badge(ui, &palette, "sparkles", 32.0);
                    ui.label(
                        RichText::new("AI Assistant")
                            .size(25.0)
                            .color(palette.text)
                            .strong(),
                    );
                });
                ui.label(
                    RichText::new(
                        "An optional, explicit chat assistant with read and write access to local data through confirmation-gated app tools. It cannot change system settings, backups, updates or API keys. Voice input transcribes with DeepSeek ASR.",
                    )
                    .size(12.5)
                    .color(palette.muted),
                );
                ui.add_space(14.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Assistant panel")
                                .size(15.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui::pill(
                            ui,
                            if panel_open { "Open" } else { "Collapsed" },
                            if panel_open {
                                palette.accent
                            } else {
                                palette.muted
                            },
                            palette.elevated,
                        );
                    });
                    ui.label(
                        RichText::new(
                            "The right-side panel is the chat surface. Typed messages are sent when you press Send or Enter; a finished voice transcription is sent automatically. No AI request runs without a user action.",
                        )
                        .size(12.0)
                        .color(palette.muted),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(if panel_open {
                                        "Collapse panel"
                                    } else {
                                        "Open panel"
                                    })
                                    .size(13.0),
                                ),
                            )
                            .clicked()
                        {
                            toggle_panel = true;
                        }
                        if ui::secondary_button(ui, "Open AI settings").clicked() {
                            open_settings = true;
                        }
                    });
                });
                ui.add_space(12.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Provider status")
                            .size(15.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    match provider {
                        Some(kind) => {
                            let descriptor = kind.descriptor();
                            ui.label(
                                RichText::new(descriptor.display_name)
                                    .size(13.0)
                                    .color(palette.text),
                            );
                            ui.label(
                                RichText::new(descriptor.description)
                                    .size(11.5)
                                    .color(palette.muted),
                            );
                            if !model.trim().is_empty() {
                                ui.label(
                                    RichText::new(format!("Model preference: {model}"))
                                        .size(11.5)
                                        .color(palette.muted),
                                );
                            }
                        }
                        None => {
                            ui.label(
                                RichText::new("The configured provider is not recognised.")
                                    .size(12.0)
                                    .color(palette.warning),
                            );
                        }
                    }
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Explicit chat networking is available for DeepSeek and OpenAI-compatible endpoints. API keys are stored in your OS keyring; the endpoint field must be an http(s) URL, not an API key.",
                        )
                        .size(11.0)
                        .color(palette.muted),
                    );
                    ui.label(
                        RichText::new(
                            "The assistant can read local records and propose creates, updates, logs and deletes across every data module. Every write or delete is shown as a preview and requires approval in the assistant panel. Tool results and proposed changes are sent to the configured provider as part of that explicit chat.",
                        )
                        .size(11.0)
                        .color(palette.muted),
                    );
                });
                ui.add_space(12.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Safety contract")
                            .size(15.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    for rule in [
                        "AI tools call documented application services, never SQLite directly.",
                        "Read-only tools run only after the user presses Send.",
                        "Read tools run after Send. Write and delete operations only propose changes; the user must approve each preview before execution.",
                        "Destructive operations are clearly marked in the preview and operate under the same explicit approval.",
                        "Only the minimum local records needed for the request are returned to the model.",
                        "There are no automatic background AI requests.",
                    ] {
                        ui.label(
                            RichText::new(format!("·  {rule}"))
                                .size(11.5)
                                .color(palette.muted),
                        );
                    }
                });
                ui.add_space(12.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Available tools")
                            .size(15.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Read: app_read (all data modules, including journal bodies)
Propose (approval required): app_apply (creates, updates, logs, completions, links and deletes)
Discover: app_catalog (exact resources, operation types and fields)
Shortcuts: tasks_create · tasks_update · tasks_complete",
                        )
                        .size(11.5)
                        .color(palette.muted),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Voice: the microphone button records locally with arecord. Stop & transcribe sends the clip to DeepSeek ASR and automatically sends the transcript as the next assistant message.",
                        )
                        .size(11.0)
                        .color(palette.muted),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "The provider, credential, tool and confirmation contracts are \
                             defined in pcc-integrations and documented in docs/ARCHITECTURE.md.",
                        )
                        .size(10.5)
                        .color(palette.muted),
                    );
                });
                ui.add_space(12.0);
                ui.label(
                    RichText::new(
                        "Provider networking is explicit. OS-keyring credentials, full-app AI read tools and confirmation-gated app writes are implemented; local model serving remains future work.",
                    )
                    .size(10.5)
                    .color(palette.muted),
                );
            });

        if toggle_panel {
            self.toggle_ai_panel();
        }
        if open_settings {
            self.navigate_to(SETTINGS_MODULE);
        }
    }
}
