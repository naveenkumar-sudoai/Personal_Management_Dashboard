//! Wellness routines, today's check-in and completion history.

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, Ui};
use pcc_life::{Routine, RoutineId};

use crate::app::PccApp;
use crate::theme::Palette;
use crate::ui;
use crate::views::journal::markdown_preview;

#[derive(Default)]
struct WellnessActions {
    select: Option<RoutineId>,
    new_routine: bool,
    edit: Option<Routine>,
    delete: Option<Routine>,
    archived: Option<(RoutineId, bool)>,
    completed: Option<(RoutineId, bool)>,
}

impl PccApp {
    pub(crate) fn wellness_view(&mut self, ui: &mut Ui) {
        let palette = self.palette();
        let mut actions = WellnessActions::default();
        let search = self.wellness.search.trim().to_lowercase();
        let listed: Vec<Routine> = self
            .wellness
            .routines
            .iter()
            .filter(|routine| {
                (self.wellness.include_archived || !routine.archived)
                    && (search.is_empty()
                        || routine.name.to_lowercase().contains(&search)
                        || routine.description.to_lowercase().contains(&search)
                        || routine.notes.to_lowercase().contains(&search))
            })
            .cloned()
            .collect();
        let selected = self
            .wellness
            .selected_id
            .and_then(|id| {
                self.wellness
                    .routines
                    .iter()
                    .find(|routine| routine.id == id)
            })
            .cloned();
        let selected_for_view = selected.clone();
        let today_logs = self.wellness.today_logs.clone();
        let selected_logs = self.wellness.selected_logs.clone();
        let today = self.current_date;

        egui::Panel::left("routine_list_panel")
            .resizable(false)
            .exact_size(265.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 0)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Wellness")
                            .size(19.0)
                            .color(palette.text)
                            .strong(),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::primary_button(ui, &palette, "+ New").clicked() {
                            actions.new_routine = true;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.wellness.search)
                        .hint_text("Search routines…")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(4.0);
                ui.checkbox(&mut self.wellness.include_archived, "Show archived");
                ui.add_space(6.0);
                ScrollArea::vertical()
                    .id_salt("routine_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if listed.is_empty() {
                            ui.label(
                                RichText::new(if self.wellness.routines.is_empty() {
                                    "No routines yet. Add a practice you want to keep."
                                } else {
                                    "No routines match this view."
                                })
                                .size(11.0)
                                .color(palette.muted),
                            );
                        }
                        for routine in &listed {
                            let selected_row = self.wellness.selected_id == Some(routine.id);
                            let label = format!(
                                "{}  ·  {}",
                                routine.name,
                                if routine.archived {
                                    "Archived".to_owned()
                                } else {
                                    routine.schedule_label()
                                }
                            );
                            let response = ui.add(
                                egui::Button::new(RichText::new(label).size(11.5).color(
                                    if selected_row {
                                        palette.accent
                                    } else {
                                        palette.text
                                    },
                                ))
                                .frame(selected_row)
                                .fill(if selected_row {
                                    palette.accent_soft
                                } else {
                                    egui::Color32::TRANSPARENT
                                })
                                .corner_radius(egui::CornerRadius::same(6))
                                .min_size(egui::vec2(ui.available_width(), 30.0)),
                            );
                            if response.clicked() {
                                actions.select = Some(routine.id);
                            }
                        }
                    });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(18, 0)))
            .show(ui, |ui| {
                let Some(routine) = selected_for_view else {
                    ui.vertical_centered(|ui| {
                        ui.add_space(80.0);
                        ui.label(
                            RichText::new("Wellness")
                                .size(24.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Create small daily or weekly practices and keep a calm history of what you completed.",
                            )
                            .size(12.5)
                            .color(palette.muted),
                        );
                        ui.add_space(14.0);
                        if ui::primary_button(ui, &palette, "+ New routine").clicked() {
                            actions.new_routine = true;
                        }
                    });
                    return;
                };
                header(ui, &palette, &routine, &mut actions);
                ui.add_space(8.0);
                ui.label(
                    RichText::new(if routine.description.trim().is_empty() {
                        "No description yet."
                    } else {
                        routine.description.as_str()
                    })
                    .size(12.5)
                    .color(if routine.description.trim().is_empty() {
                        palette.muted
                    } else {
                        palette.text
                    }),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui::pill(
                        ui,
                        &routine.schedule_label(),
                        palette.accent,
                        palette.elevated,
                    );
                    if routine.is_due(today) {
                        ui::pill(ui, "Scheduled today", palette.success, palette.elevated);
                    } else {
                        ui::pill(ui, "Not scheduled today", palette.muted, palette.elevated);
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} completions",
                            selected_logs.len()
                        ))
                        .size(11.0)
                        .color(palette.muted),
                    );
                });
                ui.add_space(10.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let completed = today_logs
                        .iter()
                        .any(|log| log.routine_id == routine.id);
                    let mut checked = completed;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Today's check-in")
                                .size(12.0)
                                .color(palette.text)
                                .strong(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.checkbox(&mut checked, "Completed").changed() {
                                actions.completed = Some((routine.id, checked));
                            }
                        });
                    });
                    ui.label(
                        RichText::new(today.format("%A, %d %B %Y").to_string())
                            .size(11.0)
                            .color(palette.muted),
                    );
                });
                ui.add_space(8.0);

                ui.columns(2, |columns| {
                    columns[0].vertical(|ui| {
                        ui::card(&palette).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("Notes")
                                    .size(12.0)
                                    .color(palette.text)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            if routine.notes.trim().is_empty() {
                                ui.label(
                                    RichText::new("No notes yet. Edit the routine to add steps or intentions.")
                                        .size(11.0)
                                        .color(palette.muted),
                                );
                            } else {
                                markdown_preview(ui, &routine.notes, &palette);
                            }
                        });
                    });
                    columns[1].vertical(|ui| {
                        ui::card(&palette).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(
                                RichText::new("History")
                                    .size(12.0)
                                    .color(palette.text)
                                    .strong(),
                            );
                            if selected_logs.is_empty() {
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("No completions recorded yet.")
                                        .size(11.0)
                                        .color(palette.muted),
                                );
                                return;
                            }
                            for log in selected_logs.iter().take(12) {
                                ui.add_space(5.0);
                                ui.label(
                                    RichText::new(log.log_date.format("%A, %d %b %Y").to_string())
                                        .size(11.0)
                                        .color(palette.text),
                                );
                                if !log.note.trim().is_empty() {
                                    ui.label(
                                        RichText::new(log.note.trim())
                                            .size(10.5)
                                            .color(palette.muted),
                                    );
                                }
                            }
                            if selected_logs.len() > 12 {
                                ui.label(
                                    RichText::new(format!(
                                        "+{} older completions",
                                        selected_logs.len() - 12
                                    ))
                                    .size(10.5)
                                    .color(palette.muted),
                                );
                            }
                        });
                    });
                });
                ui.add_space(16.0);
            });

        if actions.new_routine {
            self.open_new_routine();
        }
        if let Some(routine_id) = actions.select {
            self.select_routine(routine_id);
        }
        if let Some(routine) = actions.edit {
            self.open_routine_editor(&routine);
        }
        if let Some(routine) = actions.delete {
            self.ask_delete_routine(&routine);
        }
        if let Some((routine_id, archived)) = actions.archived {
            self.set_routine_archived(routine_id, archived);
        }
        if let Some((routine_id, completed)) = actions.completed {
            self.set_routine_completed_today(routine_id, completed);
        }
    }
}

fn header(ui: &mut Ui, palette: &Palette, routine: &Routine, actions: &mut WellnessActions) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(&routine.name)
                    .size(21.0)
                    .color(palette.text)
                    .strong(),
            );
            if routine.archived {
                ui.label(RichText::new("Archived").size(11.0).color(palette.warning));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.small_button("Delete").clicked() {
                actions.delete = Some(routine.clone());
            }
            if ui
                .small_button(if routine.archived {
                    "Restore"
                } else {
                    "Archive"
                })
                .clicked()
            {
                actions.archived = Some((routine.id, !routine.archived));
            }
            if ui.small_button("Edit").clicked() {
                actions.edit = Some(routine.clone());
            }
        });
    });
}
