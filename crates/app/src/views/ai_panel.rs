//! The optional right-side assistant panel.

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Ui};
use pcc_integrations::AiProviderKind;

use crate::app::PccApp;
use crate::ui;

impl PccApp {
    pub(crate) fn show_ai_panel(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let context_name = self
            .current_module_definition()
            .map(|definition| definition.name)
            .unwrap_or("Personal Command Center");
        let provider_id = self.config.ai.provider.clone();
        let provider = AiProviderKind::from_id(&provider_id);
        let model = self.config.ai.model.clone();
        let mut close = false;
        let mut open_settings = false;

        egui::Panel::right("pcc_ai_panel")
            .resizable(true)
            .default_size(360.0)
            .min_size(300.0)
            .max_size(480.0)
            .frame(
                egui::Frame::new()
                    .fill(palette.card)
                    .inner_margin(egui::Margin::symmetric(16, 16)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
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

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);

                let footer_height = 92.0;
                let scroll_height = (ui.available_height() - footer_height).max(140.0);
                ScrollArea::vertical()
                    .id_salt("ai_panel_scroll")
                    .auto_shrink([false, false])
                    .max_height(scroll_height)
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .fill(palette.elevated)
                            .corner_radius(egui::CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Not connected")
                                        .size(13.0)
                                        .color(palette.text)
                                        .strong(),
                                );
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(
                                        "Provider networking is scheduled for Phase 6. This build \
                                         makes no AI network requests, including in the background.",
                                    )
                                    .size(11.5)
                                    .color(palette.muted),
                                );
                            });

                        ui.add_space(12.0);
                        ui::section_label(ui, &palette, "Configured provider");
                        ui.add_space(4.0);
                        let (provider_name, provider_detail) = match provider {
                            Some(kind) => (
                                kind.descriptor().display_name,
                                kind.descriptor().description,
                            ),
                            None => (
                                "Unknown provider",
                                "The configured provider id is not recognised by this build.",
                            ),
                        };
                        ui.label(
                            RichText::new(provider_name)
                                .size(13.0)
                                .color(palette.text),
                        );
                        ui.label(
                            RichText::new(provider_detail)
                                .size(11.5)
                                .color(palette.muted),
                        );
                        if !model.trim().is_empty() {
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(format!("Model: {model}"))
                                    .size(11.0)
                                    .color(palette.muted),
                            );
                        }

                        ui.add_space(14.0);
                        ui::section_label(ui, &palette, "Planned capabilities");
                        ui.add_space(3.0);
                        for capability in [
                            "Search tasks and read goals",
                            "Summarise project activity",
                            "Find recipes and ingredients",
                            "Draft journal entries",
                            "Read inventory",
                        ] {
                            ui.label(
                                RichText::new(format!("·  {capability}"))
                                    .size(11.5)
                                    .color(palette.muted),
                            );
                        }
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "Every write will require confirmation, and deletion will require \
                                 explicit confirmation. The assistant will use application \
                                 services, never direct database access.",
                            )
                            .size(11.0)
                            .color(palette.muted),
                        );
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                if ui::secondary_button(ui, "AI settings").clicked() {
                    open_settings = true;
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new("No API key is stored in configuration files.")
                        .size(10.5)
                        .color(palette.muted),
                );
            });

        if close {
            self.toggle_ai_panel();
        }
        if open_settings {
            self.navigate_to(pcc_core::SETTINGS_MODULE);
        }
    }
}
