//! One task row in the Planning list.

use chrono::NaiveDate;
use eframe::egui::{Align, Label, Layout, RichText, Sense, Ui};
use pcc_tasks::{Task, TaskCategory, TaskId, TaskPriority};

use crate::formatting;
use crate::theme::Palette;
use crate::ui;

/// Interaction produced by a task row.
pub(super) enum TaskRowAction {
    None,
    Toggle { id: TaskId, completed: bool },
    Select { id: TaskId, selected: bool },
    Open(Task),
    Delete(Task),
}

pub(super) fn task_row(
    ui: &mut Ui,
    task: &Task,
    palette: &Palette,
    categories: &[TaskCategory],
    today: NaiveDate,
    selectable: bool,
    selected: bool,
) -> TaskRowAction {
    let mut action = TaskRowAction::None;
    let completed = task.is_completed();

    ui.horizontal(|ui| {
        if selectable {
            let mut checked = selected;
            if ui.checkbox(&mut checked, "").changed() {
                action = TaskRowAction::Select {
                    id: task.id,
                    selected: checked,
                };
            }
        }
        if ui::task_checkbox(ui, completed, palette).clicked() {
            action = TaskRowAction::Toggle {
                id: task.id,
                completed: !completed,
            };
        }

        let content_width = (ui.available_width() - 8.0).max(140.0);
        ui.vertical(|ui| {
            ui.set_width(content_width);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let menu =
                    ui.menu_button(RichText::new("⋯").size(17.0).color(palette.muted), |ui| {
                        if ui.button("Edit task").clicked() {
                            action = TaskRowAction::Open(task.clone());
                            ui.close();
                        }
                        let completion_label = if completed {
                            "Reopen task"
                        } else {
                            "Complete task"
                        };
                        if ui.button(completion_label).clicked() {
                            action = TaskRowAction::Toggle {
                                id: task.id,
                                completed: !completed,
                            };
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .button(RichText::new("Delete task").color(palette.danger))
                            .clicked()
                        {
                            action = TaskRowAction::Delete(task.clone());
                            ui.close();
                        }
                    });
                menu.response.on_hover_text("Task actions");

                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let mut title = RichText::new(&task.title).size(13.2).color(if completed {
                        palette.muted
                    } else {
                        palette.text
                    });
                    if completed {
                        title = title.strikethrough();
                    }
                    let title_response = ui
                        .add(Label::new(title).sense(Sense::click()).truncate())
                        .on_hover_text("Open task");
                    if title_response.clicked() {
                        action = TaskRowAction::Open(task.clone());
                    }
                });
            });

            ui.add_space(2.0);
            metadata(ui, task, palette, categories, today);
        });
    });

    action
}

fn metadata(
    ui: &mut Ui,
    task: &Task,
    palette: &Palette,
    categories: &[TaskCategory],
    today: NaiveDate,
) {
    ui.horizontal_wrapped(|ui| {
        let completed = task.is_completed();
        if let Some(completed_at) = task.completed_at {
            ui.label(
                RichText::new(format!(
                    "Completed {}",
                    formatting::local_timestamp(completed_at)
                ))
                .size(10.5)
                .color(palette.muted),
            );
        }

        if let Some(due_date) = task.due_date {
            if completed {
                ui.label(
                    RichText::new(format!("was due {}", due_date.format("%d %b %Y")))
                        .size(10.5)
                        .color(palette.muted),
                );
            } else {
                let (label, overdue) = formatting::due_text(due_date, today);
                ui::pill(
                    ui,
                    &label,
                    if overdue {
                        palette.danger
                    } else {
                        palette.muted
                    },
                    palette.elevated,
                );
            }
        }

        let priority_color = match task.priority {
            TaskPriority::Low | TaskPriority::Medium => palette.muted,
            TaskPriority::High => palette.warning,
            TaskPriority::Urgent => palette.danger,
        };
        ui.label(
            RichText::new(format!("● {}", task.priority.label()))
                .size(10.5)
                .color(priority_color),
        );

        if let Some(category_id) = task.category_id
            && let Some(category) = categories
                .iter()
                .find(|category| category.id == category_id)
        {
            ui.label(
                RichText::new(&category.name)
                    .size(10.5)
                    .color(palette.muted),
            );
        }

        for tag in task.tags.iter().take(3) {
            ui.label(
                RichText::new(format!("#{tag}"))
                    .size(10.5)
                    .color(palette.accent),
            );
        }
        if task.tags.len() > 3 {
            ui.label(
                RichText::new(format!("+{}", task.tags.len() - 3))
                    .size(10.5)
                    .color(palette.muted),
            );
        }

        if !task.subtasks.is_empty() {
            ui.label(
                RichText::new(format!(
                    "{}/{} subtasks",
                    task.completed_subtask_count(),
                    task.subtasks.len()
                ))
                .size(10.5)
                .color(palette.muted),
            );
        }

        if task.recurrence.is_recurring() {
            ui.label(
                RichText::new(format!("↻ {}", task.recurrence.label()))
                    .size(10.5)
                    .color(palette.muted),
            );
        }
    });
}
