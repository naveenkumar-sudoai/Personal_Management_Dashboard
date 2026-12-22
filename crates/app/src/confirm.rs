//! Explicit confirmation for destructive task operations.

use eframe::egui::{self, Align, Context, Id, Layout, RichText};
use pcc_tasks::TaskId;

use crate::theme::Palette;
use crate::ui;

/// Destructive operations that require confirmation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConfirmAction {
    /// Permanently delete a task.
    DeleteTask(TaskId),
}

/// State for the confirmation modal.
pub(crate) struct ConfirmDialog {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) confirm_label: String,
    pub(crate) action: ConfirmAction,
    pub(crate) error: Option<String>,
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
                if ui::danger_button(ui, palette, &state.confirm_label).clicked() {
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
