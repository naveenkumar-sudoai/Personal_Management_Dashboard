//! The AI Assistant module page.

use eframe::egui::{self, Checkbox, RichText, ScrollArea, Ui};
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
                ui.label(
                    RichText::new("✦  AI Assistant")
                        .size(25.0)
                        .color(palette.text)
                        .strong(),
                );
                ui.label(
                    RichText::new(
                        "An optional assistant that will use explicit application services, not \
                         your database directly.",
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
                            "The panel can be opened from any module. It shows the current \
                             module context and provider settings; it does not send a prompt in \
                             this milestone.",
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
                    let mut unavailable = false;
                    ui.add_enabled(
                        false,
                        Checkbox::new(&mut unavailable, "Provider connection (Phase 6)"),
                    );
                    ui.label(
                        RichText::new(
                            "No AI network client is included in Phase 1. No AI request is made, \
                             automatically or otherwise. API credentials are not stored in \
                             config.toml.",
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
                        "AI will use documented application services and tools, never SQLite directly.",
                        "Read-only tool calls run only with the user's permission.",
                        "Creating or editing a record requires confirmation.",
                        "Deleting a record requires explicit confirmation.",
                        "Only the minimum necessary context will be sent to an external provider.",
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
                        RichText::new("Planned tool surface")
                            .size(15.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Search and create tasks · read goals · read projects and summarise activity · search ingredients and recipes · draft journal entries · read inventory · help organise schedules.",
                        )
                        .size(11.5)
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
                        "The current milestone implements the panel UI, settings and contracts. \
                         No AI provider networking is active.",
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
