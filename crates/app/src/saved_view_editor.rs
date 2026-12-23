//! Save-current-task-view modal.

use eframe::egui::{self, Align, Context, Id, Layout, RichText, TextEdit};

use crate::theme::Palette;
use crate::ui;

/// Result of rendering the save-view modal.
pub(crate) enum SavedViewEditorAction {
    None,
    Cancel,
    Save(String),
}

/// Save-view form state.
pub(crate) struct SavedViewEditorState {
    pub(crate) name: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl SavedViewEditorState {
    pub(crate) fn new() -> Self {
        Self {
            name: String::new(),
            error: None,
            focus_name: true,
        }
    }
}

/// Render the modal.
pub(crate) fn show(
    ctx: &Context,
    state: &mut SavedViewEditorState,
    palette: &Palette,
) -> SavedViewEditorAction {
    let mut action = SavedViewEditorAction::None;
    let modal = egui::Modal::new(Id::unique("saved_view_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(500.0);
            if ui::modal_header(
                ui,
                palette,
                "Save current task view",
                Some("The current base view, search and optional filters are stored locally."),
            )
            .clicked()
            {
                action = SavedViewEditorAction::Cancel;
            }
            ui.add_space(4.0);
            ui::field_label(ui, palette, "Name");
            let response = ui.add(
                TextEdit::singleline(&mut state.name)
                    .hint_text("e.g. Urgent work this week")
                    .desired_width(f32::INFINITY),
            );
            if state.focus_name {
                response.request_focus();
                state.focus_name = false;
            }
            if let Some(error) = &state.error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save view").clicked() {
                    if state.name.trim().is_empty() {
                        state.error = Some("A saved view needs a name.".to_owned());
                    } else {
                        action = SavedViewEditorAction::Save(state.name.clone());
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = SavedViewEditorAction::Cancel;
                }
            });
        });
    if matches!(action, SavedViewEditorAction::None) && modal.should_close() {
        action = SavedViewEditorAction::Cancel;
    }
    action
}
