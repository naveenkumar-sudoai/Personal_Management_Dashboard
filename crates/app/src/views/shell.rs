//! Persistent sidebar and top bar.

use eframe::egui::{self, Align, CornerRadius, FontFamily, Layout, RichText, Sense, Stroke, Ui};
use pcc_core::{
    AI_MODULE, CALENDAR_MODULE, HOME_MODULE, INVENTORY_MODULE, JOURNAL_MODULE, KITCHEN_MODULE,
    PLANNING_MODULE, PROJECTS_MODULE, SETTINGS_MODULE, WELLNESS_MODULE,
};

use crate::app::PccApp;
use crate::formatting;
use crate::ui;
use crate::ui::status_marker_color;

impl PccApp {
    pub(crate) fn show_sidebar(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let modules = self.visible_modules();
        let selected = self.current_module.clone();
        let mut navigate_to = None;

        egui::Panel::left("pcc_sidebar")
            .resizable(false)
            .exact_size(228.0)
            .frame(ui::sidebar_frame(&palette))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui::brand_mark(ui, &palette);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("PERSONAL")
                                .size(9.5)
                                .color(palette.faint)
                                .family(FontFamily::Monospace)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Command Center")
                                .size(15.0)
                                .color(palette.text)
                                .strong(),
                        );
                    });
                });

                ui.add_space(14.0);

                let footer_height = 50.0;
                let scroll_height = (ui.available_height() - footer_height).max(120.0);
                egui::ScrollArea::vertical()
                    .id_salt("sidebar_navigation_scroll")
                    .auto_shrink([false, false])
                    .max_height(scroll_height)
                    .show(ui, |ui| {
                        let mut last_group = "";
                        for module_definition in &modules {
                            let group = module_group(module_definition.id);
                            if group != last_group {
                                if !last_group.is_empty() {
                                    ui.add_space(10.0);
                                }
                                ui::section_label(ui, &palette, group);
                                last_group = group;
                            }
                            let marker = if module_definition.id == AI_MODULE {
                                None
                            } else {
                                status_marker_color(module_definition.status, &palette)
                            };
                            let response = ui::nav_item(
                                ui,
                                &palette,
                                module_definition.icon,
                                module_definition.name,
                                selected == module_definition.id,
                                marker,
                            );
                            let tooltip = format!(
                                "{}\n\n{} — {}",
                                module_definition.description,
                                module_definition.status.label(),
                                module_definition.status_detail
                            );
                            if response.on_hover_text(tooltip).clicked() {
                                navigate_to = Some(module_definition.id.to_owned());
                            }
                        }
                    });

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("LOCAL-FIRST / v{}", env!("CARGO_PKG_VERSION")))
                            .size(9.5)
                            .color(palette.muted)
                            .family(FontFamily::Monospace),
                    );
                    ui.label(
                        RichText::new("Data stays on this device")
                            .size(10.5)
                            .color(palette.muted),
                    );
                    ui.add_space(4.0);
                    ui.separator();
                });

                let clip = ui.clip_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(clip.right(), clip.top()),
                        egui::pos2(clip.right(), clip.bottom()),
                    ],
                    Stroke::new(1.0, palette.border),
                );
            });

        if let Some(module_id) = navigate_to {
            self.navigate_to(&module_id);
        }
    }

    pub(crate) fn show_topbar(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let module_name = self
            .current_module_definition()
            .map(|definition| definition.name)
            .unwrap_or("Personal Command Center");
        let date = formatting::long_local_date(self.current_date);
        let ai_open = self.config.ai.panel_open;
        let mut open_search = false;
        let mut open_ai = false;
        let mut open_new_task = false;

        egui::Panel::top("pcc_topbar")
            .resizable(false)
            .frame(ui::topbar_frame(&palette))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(module_name)
                                .size(21.0)
                                .color(palette.strong)
                                .strong(),
                        );
                        ui.label(RichText::new(date).size(11.0).color(palette.muted));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::primary_button(ui, &palette, "+ New task").clicked() {
                            open_new_task = true;
                        }

                        let ai_text = RichText::new("✦  AI").size(12.5).color(if ai_open {
                            palette.accent
                        } else {
                            palette.text
                        });
                        let ai_button = egui::Button::new(ai_text)
                            .fill(if ai_open {
                                palette.accent_soft
                            } else {
                                palette.elevated
                            })
                            .stroke(if ai_open {
                                Stroke::new(1.0, palette.accent)
                            } else {
                                Stroke::NONE
                            })
                            .corner_radius(CornerRadius::same(8))
                            .min_size(egui::vec2(0.0, 34.0));
                        if ui
                            .add(ai_button)
                            .on_hover_text("Toggle the optional AI assistant panel (Ctrl+J)")
                            .clicked()
                        {
                            open_ai = true;
                        }

                        let search_button = egui::Button::new(
                            RichText::new("⌕  Search   Ctrl K")
                                .size(12.0)
                                .color(palette.muted),
                        )
                        .fill(palette.elevated)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(egui::vec2(0.0, 34.0));
                        if ui
                            .add(search_button)
                            .on_hover_text("Search tasks or jump to a module")
                            .clicked()
                        {
                            open_search = true;
                        }

                        egui::Frame::new()
                            .fill(palette.elevated)
                            .stroke(Stroke::new(1.0, palette.border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(9, 5))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let (marker, _) = ui
                                        .allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                                    ui.painter().circle_filled(
                                        marker.center(),
                                        3.5,
                                        ui::with_alpha(palette.success, 38),
                                    );
                                    ui.painter().circle_filled(
                                        marker.center(),
                                        1.8,
                                        palette.success,
                                    );
                                    ui.label(
                                        RichText::new("LOCAL")
                                            .size(9.0)
                                            .color(palette.muted)
                                            .family(FontFamily::Monospace),
                                    );
                                });
                            });
                    });
                });

                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left(), rect.bottom()),
                        egui::pos2(rect.right(), rect.bottom()),
                    ],
                    Stroke::new(1.0, palette.border),
                );
            });

        if open_search {
            self.open_search();
        }
        if open_ai {
            self.toggle_ai_panel();
        }
        if open_new_task {
            self.open_new_task();
        }
    }
}

fn module_group(module_id: &str) -> &'static str {
    match module_id {
        HOME_MODULE | PLANNING_MODULE | CALENDAR_MODULE => "Daily",
        WELLNESS_MODULE | KITCHEN_MODULE | PROJECTS_MODULE | INVENTORY_MODULE | JOURNAL_MODULE => {
            "Life"
        }
        AI_MODULE | SETTINGS_MODULE => "System",
        _ => "Other",
    }
}
