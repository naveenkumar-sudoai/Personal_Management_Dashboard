//! Honest, informative pages for modules that are not implemented yet.

use eframe::egui::{RichText, ScrollArea, Ui};
use pcc_core::{HOME_MODULE, module};

use crate::app::PccApp;
use crate::ui;

impl PccApp {
    pub(crate) fn planned_view(&mut self, ui: &mut Ui, module_id: &str) {
        let palette = self.palette();
        let Some(definition) = module(module_id).copied() else {
            self.navigate_to(HOME_MODULE);
            return;
        };

        let mut go_home = false;
        ScrollArea::vertical()
            .id_salt("planned_module_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}  {}",
                            definition.icon, definition.name
                        ))
                        .size(25.0)
                        .color(palette.text)
                        .strong(),
                    );
                    ui::pill(
                        ui,
                        &format!("{} · {}", definition.status.label(), definition.phase),
                        palette.warning,
                        palette.warning.gamma_multiply(0.12),
                    );
                });
                ui.add_space(5.0);
                ui.label(
                    RichText::new(definition.description)
                        .size(13.0)
                        .color(palette.muted),
                );
                ui.add_space(16.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Not implemented yet")
                            .size(15.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(definition.status_detail)
                            .size(12.0)
                            .color(palette.muted),
                    );
                    ui.add_space(12.0);
                    ui::field_label(ui, &palette, "Planned for this module");
                    let features = planned_features(definition.id);
                    if features.is_empty() {
                        ui.label(
                            RichText::new("This module's feature set is still being defined.")
                                .size(12.0)
                                .color(palette.muted),
                        );
                    } else {
                        for feature in features {
                            ui.label(
                                RichText::new(format!("·  {feature}"))
                                    .size(12.0)
                                    .color(palette.muted),
                            );
                        }
                    }
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(
                            "No data for this module is being stored or shown in this build. \
                             Implementation status is tracked in docs/IMPLEMENTATION_STATUS.md.",
                        )
                        .size(11.0)
                        .color(palette.muted),
                    );
                    ui.add_space(10.0);
                    if ui::secondary_button(ui, "Back to Home").clicked() {
                        go_home = true;
                    }
                });
            });

        if go_home {
            self.navigate_to(HOME_MODULE);
        }
    }
}

fn planned_features(module_id: &str) -> &'static [&'static str] {
    match module_id {
        pcc_core::CALENDAR_MODULE => &[
            "Monthly, weekly and daily calendar views",
            "Local events, appointments, descriptions and reminders",
            "Recurring events",
            "Task due dates shown alongside calendar events",
        ],
        pcc_core::WELLNESS_MODULE => &[
            "Custom exercise, yoga, meditation and routine records",
            "Duration, sets, repetitions, notes and completion",
            "Personal activity history",
            "A routine builder for daily or weekly schedules",
        ],
        pcc_core::KITCHEN_MODULE => &[
            "Flexible Indian-cooking ingredient records with aliases",
            "Custom recipes and serving-size recalculation",
            "Ingredient availability and missing-ingredient checks",
            "Daily and weekly meal plans",
            "User-entered supplements and intake history",
            "Shopping lists without silent pantry deductions",
        ],
        pcc_core::PROJECTS_MODULE => &[
            "Project records, milestones, notes and history",
            "Read-only Git history and repository status",
            "Focused project timer that survives restarts",
            "Session review with commits, changed files and notes",
        ],
        pcc_core::JOURNAL_MODULE => &[
            "Markdown daily entries with preview and autosave",
            "Customisable end-of-day prompts",
            "Entry search, tags and project links",
            "Markdown export and optional Obsidian linking",
        ],
        pcc_core::INVENTORY_MODULE => &[
            "Personal tools and equipment records",
            "Electronics component inventory with stock levels",
            "Maintenance history and datasheet links",
            "Search and filtering, with future QR labels",
        ],
        _ => &[],
    }
}
