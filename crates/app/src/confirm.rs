//! Explicit confirmation for destructive task operations.

use eframe::egui::{self, Align, Context, Id, Layout, RichText};
use pcc_life::{
    CalendarEvent, CalendarEventId, Goal, GoalId, JournalEntry, JournalEntryId, Milestone,
    MilestoneId, Project, ProjectId, ProjectMilestone, ProjectMilestoneId, Routine, RoutineId,
};
use pcc_tasks::TaskId;

use crate::theme::Palette;
use crate::ui;

/// Operations that require explicit confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConfirmAction {
    /// Permanently delete a task.
    DeleteTask(TaskId),
    /// Install an already downloaded and verified application update.
    InstallUpdate,
    /// Delete a goal and its milestones. Linked tasks remain.
    DeleteGoal(GoalId),
    /// Delete a milestone.
    DeleteMilestone(MilestoneId),
    /// Delete a calendar event or its whole recurring series.
    DeleteCalendarEvent(CalendarEventId),
    /// Delete a journal entry.
    DeleteJournalEntry(JournalEntryId),
    /// Delete a project with its milestones, sessions and task links.
    DeleteProject(ProjectId),
    /// Delete one project milestone.
    DeleteProjectMilestone(ProjectMilestoneId),
    /// Delete a wellness routine and its completion history.
    DeleteRoutine(RoutineId),
    /// Switch back to the retained previous application version.
    RollbackUpdate,
}

/// State for the confirmation modal.
pub(crate) struct ConfirmDialog {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) confirm_label: String,
    pub(crate) action: ConfirmAction,
    pub(crate) error: Option<String>,
    pub(crate) destructive: bool,
}

impl ConfirmDialog {
    /// Build a delete-task confirmation.
    pub(crate) fn delete_task(task: &pcc_tasks::Task) -> Self {
        let detail = match task.subtasks.len() {
            0 => "It will be deleted from this device.".to_owned(),
            1 => "It and its 1 subtask will be deleted from this device.".to_owned(),
            count => format!("It and its {count} subtasks will be deleted from this device."),
        };
        Self {
            title: "Delete task?".to_owned(),
            message: format!("“{}”. {detail} This cannot be undone.", task.title),
            confirm_label: "Delete task".to_owned(),
            action: ConfirmAction::DeleteTask(task.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a goal-deletion confirmation.
    pub(crate) fn delete_goal(goal: &Goal) -> Self {
        Self {
            title: "Delete goal?".to_owned(),
            message: format!(
                "“{}”. Its milestones and task links will be removed. Linked tasks will remain. \
                 This cannot be undone.",
                goal.title
            ),
            confirm_label: "Delete goal".to_owned(),
            action: ConfirmAction::DeleteGoal(goal.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a milestone-deletion confirmation.
    pub(crate) fn delete_milestone(milestone: &Milestone) -> Self {
        Self {
            title: "Delete milestone?".to_owned(),
            message: format!("“{}”. This cannot be undone.", milestone.title),
            confirm_label: "Delete milestone".to_owned(),
            action: ConfirmAction::DeleteMilestone(milestone.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a calendar-event deletion confirmation.
    pub(crate) fn delete_calendar_event(event: &CalendarEvent) -> Self {
        let scope = if event.recurrence.is_recurring() {
            "This deletes the event and its whole recurring series."
        } else {
            "This cannot be undone."
        };
        Self {
            title: "Delete event?".to_owned(),
            message: format!("“{}”. {scope}", event.title),
            confirm_label: "Delete event".to_owned(),
            action: ConfirmAction::DeleteCalendarEvent(event.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a journal-entry deletion confirmation.
    pub(crate) fn delete_journal_entry(entry: &JournalEntry) -> Self {
        let label = if entry.title.trim().is_empty() {
            entry.entry_date.to_string()
        } else {
            format!("{} ({})", entry.title, entry.entry_date)
        };
        Self {
            title: "Delete journal entry?".to_owned(),
            message: format!("“{label}”. This cannot be undone."),
            confirm_label: "Delete journal entry".to_owned(),
            action: ConfirmAction::DeleteJournalEntry(entry.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a project deletion confirmation.
    pub(crate) fn delete_project(project: &Project) -> Self {
        Self {
            title: "Delete project?".to_owned(),
            message: format!(
                "“{}” and its milestones, sessions and task links. This cannot be undone.",
                project.name
            ),
            confirm_label: "Delete project".to_owned(),
            action: ConfirmAction::DeleteProject(project.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a project-milestone deletion confirmation.
    pub(crate) fn delete_project_milestone(milestone: &ProjectMilestone) -> Self {
        Self {
            title: "Delete project milestone?".to_owned(),
            message: format!("“{}”. This cannot be undone.", milestone.title),
            confirm_label: "Delete milestone".to_owned(),
            action: ConfirmAction::DeleteProjectMilestone(milestone.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a routine deletion confirmation.
    pub(crate) fn delete_routine(routine: &Routine) -> Self {
        Self {
            title: "Delete routine?".to_owned(),
            message: format!(
                "“{}” and its completion history. This cannot be undone.",
                routine.name
            ),
            confirm_label: "Delete routine".to_owned(),
            action: ConfirmAction::DeleteRoutine(routine.id),
            error: None,
            destructive: true,
        }
    }

    /// Build a confirmation for restoring the retained previous version.
    pub(crate) fn rollback_update(current: &semver::Version, previous: &semver::Version) -> Self {
        Self {
            title: "Restore previous version?".to_owned(),
            message: format!(
                "PCC {current} will switch back to {previous}. The current version will be \
                 retained as the new recovery copy. PCC will restart, and your databases, \
                 settings and attachments are not touched."
            ),
            confirm_label: format!("Restore {previous}"),
            action: ConfirmAction::RollbackUpdate,
            error: None,
            destructive: false,
        }
    }

    /// Build an install-update confirmation after the package has been
    /// downloaded and its SHA-256 digest verified.
    pub(crate) fn install_update(version: &semver::Version) -> Self {
        Self {
            title: format!("Install version {version}?"),
            message: format!(
                "Personal Command Center {version} has been downloaded and its SHA-256 \
                 checksum verified. The currently installed version will be retained for \
                 recovery. PCC will restart after installation. Your databases, settings \
                 and attachments are not touched."
            ),
            confirm_label: "Install and restart".to_owned(),
            action: ConfirmAction::InstallUpdate,
            error: None,
            destructive: false,
        }
    }
}

/// Result of rendering the confirmation.
pub(crate) enum ConfirmResult {
    None,
    Cancel,
    Confirm(ConfirmAction),
}

/// Render the confirm modal.
pub(crate) fn show(ctx: &Context, state: &mut ConfirmDialog, palette: &Palette) -> ConfirmResult {
    let mut result = ConfirmResult::None;
    let modal = egui::Modal::new(Id::unique("confirm_destructive_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(460.0);
            if ui::modal_header(ui, palette, &state.title, None).clicked() {
                result = ConfirmResult::Cancel;
            }
            ui.add_space(6.0);
            ui.label(RichText::new(&state.message).size(13.0).color(palette.text));
            if let Some(error) = &state.error {
                ui.add_space(4.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let clicked = if state.destructive {
                    ui::danger_button(ui, palette, &state.confirm_label).clicked()
                } else {
                    ui::primary_button(ui, palette, &state.confirm_label).clicked()
                };
                if clicked {
                    result = ConfirmResult::Confirm(state.action);
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    result = ConfirmResult::Cancel;
                }
            });
        });

    if matches!(result, ConfirmResult::None) && modal.should_close() {
        result = ConfirmResult::Cancel;
    }
    result
}
