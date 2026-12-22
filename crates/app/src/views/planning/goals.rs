//! Goals and milestones inside Planning.

use eframe::egui::{self, Align, Layout, RichText, ScrollArea, TextEdit, Ui};
use pcc_life::{Goal, GoalId, GoalProgress, GoalStatus, Milestone, MilestoneId};

use crate::app::PccApp;
use crate::formatting;
use crate::theme::Palette;
use crate::ui;

enum GoalCardAction {
    Edit(Goal),
    Delete(Goal),
    SetStatus(GoalId, GoalStatus),
    AddMilestone(GoalId),
    EditMilestone(Milestone),
    DeleteMilestone(Milestone),
    ToggleMilestone(MilestoneId, bool),
}

impl PccApp {
    pub(super) fn goals_main(&mut self, ui: &mut Ui, palette: &Palette) {
        let mut new_goal = false;
        let mut clear_search = false;
        let visible: Vec<Goal> = self.goal_state.visible().into_iter().cloned().collect();
        let progress = self.goal_state.progress.clone();
        let today = self.current_date;
        let filter_label = self
            .goal_state
            .horizon_filter
            .map(|horizon| {
                format!(
                    "{} · {}",
                    self.goal_state.status_filter_label(),
                    horizon.label()
                )
            })
            .unwrap_or_else(|| self.goal_state.status_filter_label().to_owned());

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Goals")
                        .size(21.0)
                        .color(palette.text)
                        .strong(),
                );
                ui.label(
                    RichText::new(format!(
                        "{} · {}",
                        formatting::count_label(visible.len(), "goal", "goals"),
                        filter_label
                    ))
                    .size(11.5)
                    .color(palette.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "+ New goal").clicked() {
                    new_goal = true;
                }
            });
        });
        ui.add_space(12.0);

        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.goal_state.search)
                    .hint_text("Search goals…")
                    .desired_width(280.0),
            );
            if !self.goal_state.search.trim().is_empty()
                && ui.small_button("Clear search").clicked()
            {
                clear_search = true;
            }
        });
        ui.add_space(10.0);

        let mut card_actions = Vec::new();
        ScrollArea::vertical()
            .id_salt("goals_scroll")
            .auto_shrink([false, false])
            .max_height(ui.available_height().max(160.0))
            .show(ui, |ui| {
                if visible.is_empty() {
                    ui::card(palette).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui::empty_state(
                            ui,
                            palette,
                            "◎",
                            "No goals match this view",
                            "Create a goal, change the status or horizon filter, or clear the search.",
                        );
                        ui.vertical_centered(|ui| {
                            if ui::secondary_button(ui, "Create a goal").clicked() {
                                new_goal = true;
                            }
                        });
                        ui.add_space(6.0);
                    });
                } else {
                    for goal in &visible {
                        let goal_progress = progress.get(&goal.id).copied().unwrap_or_default();
                        ui::card(palette).show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            card_actions.extend(goal_card(
                                ui,
                                goal,
                                goal_progress,
                                palette,
                                today,
                            ));
                        });
                        ui.add_space(10.0);
                    }
                }
            });

        if clear_search {
            self.goal_state.search.clear();
        }
        if new_goal {
            self.open_new_goal();
        }
        for action in card_actions {
            match action {
                GoalCardAction::Edit(goal) => self.open_goal_editor(&goal),
                GoalCardAction::Delete(goal) => self.ask_delete_goal(&goal),
                GoalCardAction::SetStatus(id, status) => self.set_goal_status(id, status),
                GoalCardAction::AddMilestone(goal_id) => self.open_new_milestone(goal_id),
                GoalCardAction::EditMilestone(milestone) => self.open_milestone_editor(&milestone),
                GoalCardAction::DeleteMilestone(milestone) => self.ask_delete_milestone(&milestone),
                GoalCardAction::ToggleMilestone(id, completed) => {
                    self.set_milestone_completed(id, completed);
                }
            }
        }
    }
}

fn goal_card(
    ui: &mut Ui,
    goal: &Goal,
    progress: GoalProgress,
    palette: &Palette,
    today: chrono::NaiveDate,
) -> Vec<GoalCardAction> {
    let mut actions = Vec::new();
    let completed = goal.status == GoalStatus::Completed;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                let title = if completed {
                    RichText::new(&goal.title)
                        .size(15.0)
                        .color(palette.muted)
                        .strikethrough()
                } else {
                    RichText::new(&goal.title)
                        .size(15.0)
                        .color(palette.text)
                        .strong()
                };
                ui.label(title);
                status_pill(ui, goal.status, palette);
                ui::pill(ui, goal.horizon.label(), palette.muted, palette.elevated);
                if let Some(target_date) = goal.target_date {
                    let (label, overdue) = formatting::due_text(target_date, today);
                    ui::pill(
                        ui,
                        &format!("Target {label}"),
                        if overdue && goal.status == GoalStatus::Active {
                            palette.warning
                        } else {
                            palette.muted
                        },
                        palette.elevated,
                    );
                }
            });
            if !goal.description.trim().is_empty() {
                ui.add_space(3.0);
                ui.label(
                    RichText::new(goal.description.trim())
                        .size(11.5)
                        .color(palette.muted),
                );
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let menu = ui.menu_button(RichText::new("⋯").size(17.0).color(palette.muted), |ui| {
                if ui.button("Edit goal").clicked() {
                    actions.push(GoalCardAction::Edit(goal.clone()));
                    ui.close();
                }
                match goal.status {
                    GoalStatus::Active => {
                        if ui.button("Mark complete").clicked() {
                            actions.push(GoalCardAction::SetStatus(goal.id, GoalStatus::Completed));
                            ui.close();
                        }
                        if ui.button("Archive goal").clicked() {
                            actions.push(GoalCardAction::SetStatus(goal.id, GoalStatus::Archived));
                            ui.close();
                        }
                    }
                    GoalStatus::Completed => {
                        if ui.button("Reopen goal").clicked() {
                            actions.push(GoalCardAction::SetStatus(goal.id, GoalStatus::Active));
                            ui.close();
                        }
                        if ui.button("Archive goal").clicked() {
                            actions.push(GoalCardAction::SetStatus(goal.id, GoalStatus::Archived));
                            ui.close();
                        }
                    }
                    GoalStatus::Archived => {
                        if ui.button("Restore goal").clicked() {
                            actions.push(GoalCardAction::SetStatus(goal.id, GoalStatus::Active));
                            ui.close();
                        }
                    }
                }
                ui.separator();
                if ui
                    .button(RichText::new("Delete goal").color(palette.danger))
                    .clicked()
                {
                    actions.push(GoalCardAction::Delete(goal.clone()));
                    ui.close();
                }
            });
            menu.response.on_hover_text("Goal actions");
        });
    });

    ui.add_space(8.0);
    ui.add(
        egui::ProgressBar::new(progress.percent() as f32 / 100.0)
            .show_percentage()
            .desired_width(280.0)
            .fill(if goal.status == GoalStatus::Completed {
                palette.success
            } else {
                palette.accent
            }),
    );
    ui.add_space(4.0);
    ui.label(
        RichText::new(format!(
            "{}/{} milestones · {}/{} linked tasks",
            progress.milestone_completed,
            progress.milestone_total,
            progress.task_completed,
            progress.task_total
        ))
        .size(10.5)
        .color(palette.muted),
    );

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui::section_label(ui, palette, "Milestones");
        if ui.small_button("+ Milestone").clicked() {
            actions.push(GoalCardAction::AddMilestone(goal.id));
        }
    });
    if goal.milestones.is_empty() {
        ui.label(
            RichText::new("No milestones yet. Add measurable steps to track this goal.")
                .size(11.0)
                .color(palette.muted),
        );
    } else {
        for milestone in &goal.milestones {
            let complete = milestone.completed_at.is_some();
            ui.horizontal(|ui| {
                if ui::task_checkbox(ui, complete, palette).clicked() {
                    actions.push(GoalCardAction::ToggleMilestone(milestone.id, !complete));
                }
                let title = if complete {
                    RichText::new(&milestone.title)
                        .size(12.0)
                        .color(palette.muted)
                        .strikethrough()
                } else {
                    RichText::new(&milestone.title)
                        .size(12.0)
                        .color(palette.text)
                };
                ui.label(title);
                if let Some(due_date) = milestone.due_date {
                    let (label, overdue) = formatting::due_text(due_date, today);
                    ui::pill(
                        ui,
                        &label,
                        if overdue && !complete {
                            palette.danger
                        } else {
                            palette.muted
                        },
                        palette.elevated,
                    );
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let menu =
                        ui.menu_button(RichText::new("⋯").size(15.0).color(palette.muted), |ui| {
                            if ui.button("Edit milestone").clicked() {
                                actions.push(GoalCardAction::EditMilestone(milestone.clone()));
                                ui.close();
                            }
                            if ui
                                .button(RichText::new("Delete milestone").color(palette.danger))
                                .clicked()
                            {
                                actions.push(GoalCardAction::DeleteMilestone(milestone.clone()));
                                ui.close();
                            }
                        });
                    menu.response.on_hover_text("Milestone actions");
                });
            });
        }
    }
    if progress.task_total > 0 {
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "Linked tasks contribute to this progress. Open a task to change its goal.",
            )
            .size(10.5)
            .color(palette.muted),
        );
    }
    actions
}

fn status_pill(ui: &mut Ui, status: GoalStatus, palette: &Palette) {
    let (text, foreground) = match status {
        GoalStatus::Active => (status.label(), palette.accent),
        GoalStatus::Completed => (status.label(), palette.success),
        GoalStatus::Archived => (status.label(), palette.muted),
    };
    ui::pill(ui, text, foreground, palette.elevated);
}
