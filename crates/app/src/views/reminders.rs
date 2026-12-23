//! The Reminders module: today's check-ins, the reminder list and history.

use eframe::egui::{Align, Layout, RichText, ScrollArea, Ui};
use pcc_life::{Reminder, ReminderId};

use crate::app::PccApp;
use crate::ui;

#[derive(Default)]
struct ReminderActions {
    new: bool,
    edit: Option<Reminder>,
    delete: Option<Reminder>,
    toggle: Option<(ReminderId, bool)>,
    complete: Option<ReminderId>,
    undo: Option<ReminderId>,
    open_target: Option<String>,
}

impl PccApp {
    pub(crate) fn reminders_view(&mut self, ui: &mut Ui) {
        self.ensure_reminders();
        let palette = self.palette();
        let today = self.current_date;
        let reminders = self.reminders.reminders.clone();
        let logs = self.reminders.logs.clone();
        let mut actions = ReminderActions::default();

        ScrollArea::vertical()
            .id_salt("reminders_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("Reminders")
                                .size(22.0)
                                .color(palette.strong)
                                .strong(),
                        );
                        ui.label(
                            RichText::new(
                                "Check-ins for habits, meals, projects and journaling. Notifications fire while PCC is running.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui::primary_button(ui, &palette, "+ New reminder").clicked() {
                            actions.new = true;
                        }
                    });
                });
                ui.add_space(12.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Today")
                            .size(14.0)
                            .color(palette.title)
                            .strong(),
                    );
                    ui.add_space(2.0);
                    let mut due: Vec<&Reminder> = reminders
                        .iter()
                        .filter(|reminder| reminder.enabled && reminder.occurs_on(today))
                        .collect();
                    due.sort_by_key(|reminder| reminder.time_minute);
                    if due.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Nothing due today.")
                                    .size(11.5)
                                    .color(palette.muted),
                            );
                            if ui::chip_button(ui, &palette, "+ Reminder").clicked() {
                                actions.new = true;
                            }
                        });
                    }
                    for reminder in due {
                        let log = logs
                            .iter()
                            .find(|log| log.reminder_id == reminder.id && log.log_date == today);
                        let target = reminder
                            .target_module
                            .as_deref()
                            .and_then(pcc_core::module)
                            .map(|module| module.name);
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(reminder.time_label())
                                    .size(11.5)
                                    .color(palette.muted)
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new(&reminder.title)
                                    .size(13.0)
                                    .color(palette.text)
                                    .strong(),
                            );
                            if reminder.is_overdue_on(today) {
                                ui::pill(ui, "Overdue", palette.amber, palette.elevated);
                            }
                            if let Some(target) = target {
                                ui::pill(ui, target, palette.muted, palette.elevated);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if log.is_some() {
                                    if ui::chip_button(ui, &palette, "Undo").clicked() {
                                        actions.undo = Some(reminder.id);
                                    }
                                    ui::pill(ui, "Done", palette.success, palette.elevated);
                                } else if ui::chip_button(ui, &palette, "Done").clicked() {
                                    actions.complete = Some(reminder.id);
                                }
                                if let Some(target) = &reminder.target_module
                                    && ui::chip_button(ui, &palette, "Open").clicked()
                                {
                                    actions.open_target = Some(target.clone());
                                }
                            });
                        });
                        if let Some(log) = log
                            && !log.note.trim().is_empty()
                        {
                            ui.label(
                                RichText::new(log.note.trim())
                                    .size(10.5)
                                    .color(palette.faint),
                            );
                        }
                    }
                });
                ui.add_space(12.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("All reminders")
                            .size(14.0)
                            .color(palette.title)
                            .strong(),
                    );
                    if reminders.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("No reminders yet. Add one to start a check-in habit.")
                                .size(11.5)
                                .color(palette.muted),
                        );
                    }
                    for reminder in &reminders {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            let mut enabled = reminder.enabled;
                            if ui.checkbox(&mut enabled, "").changed() {
                                actions.toggle = Some((reminder.id, enabled));
                            }
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&reminder.title)
                                        .size(12.5)
                                        .color(if reminder.enabled {
                                            palette.text
                                        } else {
                                            palette.faint
                                        }),
                                );
                                let mut meta = format!(
                                    "{} · {}",
                                    reminder.time_label(),
                                    reminder.schedule.label()
                                );
                                if let Some(target) = reminder
                                    .target_module
                                    .as_deref()
                                    .and_then(pcc_core::module)
                                {
                                    meta.push_str(&format!(" · {}", target.name));
                                }
                                ui.label(
                                    RichText::new(meta)
                                        .size(10.0)
                                        .color(palette.faint),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.small_button("Delete").clicked() {
                                    actions.delete = Some(reminder.clone());
                                }
                                if ui.small_button("Edit").clicked() {
                                    actions.edit = Some(reminder.clone());
                                }
                            });
                        });
                    }
                });
                ui.add_space(12.0);

                ui::card(&palette).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Recent check-ins")
                            .size(14.0)
                            .color(palette.title)
                            .strong(),
                    );
                    if logs.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("No check-ins logged yet.")
                                .size(11.5)
                                .color(palette.muted),
                        );
                    }
                    for log in logs.iter().take(10) {
                        let title = reminders
                            .iter()
                            .find(|reminder| reminder.id == log.reminder_id)
                            .map(|reminder| reminder.title.as_str())
                            .unwrap_or("Deleted reminder");
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(log.log_date.format("%d %b %Y").to_string())
                                    .size(10.0)
                                    .color(palette.faint)
                                    .monospace(),
                            );
                            ui.label(
                                RichText::new(title)
                                    .size(11.5)
                                    .color(palette.text),
                            );
                        });
                        if !log.note.trim().is_empty() {
                            ui.label(
                                RichText::new(log.note.trim())
                                    .size(10.5)
                                    .color(palette.muted),
                            );
                        }
                    }
                });
            });

        if actions.new {
            self.open_new_reminder();
        }
        if let Some(reminder) = actions.edit {
            self.open_reminder_editor(&reminder);
        }
        if let Some(reminder) = actions.delete {
            self.ask_delete_reminder(&reminder);
        }
        if let Some((id, enabled)) = actions.toggle {
            self.set_reminder_enabled(id, enabled);
        }
        if let Some(id) = actions.complete {
            self.complete_reminder(id);
        }
        if let Some(id) = actions.undo {
            self.undo_reminder(id);
        }
        if let Some(module) = actions.open_target {
            self.open_reminder_target(&module);
        }
    }
}
