//! Wellness routine modal form.

use chrono::Weekday;
use eframe::egui::{self, Align, Context, Id, Layout, RichText, TextEdit};
use pcc_life::{Routine, RoutineDraft, RoutineId, RoutineSchedule};

use crate::theme::Palette;
use crate::ui;

/// Result of rendering a routine form.
pub(crate) enum RoutineEditorAction {
    None,
    Cancel,
    Save(RoutineDraft),
}

/// Editable routine form state.
pub(crate) struct RoutineEditorState {
    pub(crate) routine_id: Option<RoutineId>,
    pub(crate) draft: RoutineDraft,
    pub(crate) weekdays: [bool; 7],
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl RoutineEditorState {
    pub(crate) fn new() -> Self {
        Self {
            routine_id: None,
            draft: RoutineDraft::new(),
            weekdays: [false; 7],
            error: None,
            focus_name: true,
        }
    }

    pub(crate) fn from_routine(routine: &Routine) -> Self {
        let mut weekdays = [false; 7];
        for weekday in &routine.weekdays {
            weekdays[weekday.num_days_from_monday() as usize] = true;
        }
        Self {
            routine_id: Some(routine.id),
            draft: RoutineDraft {
                name: routine.name.clone(),
                description: routine.description.clone(),
                schedule: routine.schedule,
                weekdays: routine.weekdays.clone(),
                notes: routine.notes.clone(),
            },
            weekdays,
            error: None,
            focus_name: false,
        }
    }

    fn build_draft(&self) -> RoutineDraft {
        let mut draft = self.draft.clone();
        if draft.schedule == RoutineSchedule::Weekly {
            draft.weekdays = self
                .weekdays
                .iter()
                .enumerate()
                .filter_map(|(index, selected)| {
                    selected
                        .then(|| Weekday::try_from(index as u8).ok())
                        .flatten()
                })
                .collect();
        } else {
            draft.weekdays.clear();
        }
        draft
    }
}

/// Render the routine modal and return the requested action.
pub(crate) fn show(
    ctx: &Context,
    state: &mut RoutineEditorState,
    palette: &Palette,
) -> RoutineEditorAction {
    let mut action = RoutineEditorAction::None;
    let modal = egui::Modal::new(Id::unique("routine_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(660.0);
            let title = if state.routine_id.is_some() {
                "Edit routine"
            } else {
                "New routine"
            };
            if ui::modal_header(
                ui,
                palette,
                title,
                Some("A personal practice with a daily or weekday schedule."),
            )
            .clicked()
            {
                action = RoutineEditorAction::Cancel;
            }
            ui.add_space(4.0);
            let max_height = (ctx.content_rect().height() - 190.0).max(260.0);
            egui::ScrollArea::vertical()
                .id_salt("routine_editor_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui::field_label(ui, palette, "Name");
                    let name = ui.add(
                        TextEdit::singleline(&mut state.draft.name)
                            .hint_text("e.g. Morning stretch, Evening wind-down")
                            .desired_width(f32::INFINITY),
                    );
                    if state.focus_name {
                        name.request_focus();
                        state.focus_name = false;
                    }
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Description");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.description)
                            .hint_text("A short reminder of what this routine is")
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );
                    ui.add_space(8.0);
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Schedule");
                            egui::ComboBox::from_id_salt("routine_editor_schedule")
                                .selected_text(state.draft.schedule.label())
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for schedule in RoutineSchedule::ALL {
                                        ui.selectable_value(
                                            &mut state.draft.schedule,
                                            schedule,
                                            schedule.label(),
                                        );
                                    }
                                });
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Weekly days");
                            if state.draft.schedule == RoutineSchedule::Weekly {
                                ui.horizontal_wrapped(|ui| {
                                    let labels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
                                    for (index, label) in labels.into_iter().enumerate() {
                                        ui.checkbox(&mut state.weekdays[index], label);
                                    }
                                });
                            } else {
                                ui.label(
                                    RichText::new("Every day").size(11.0).color(palette.muted),
                                );
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Notes (Markdown)");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.notes)
                            .hint_text("Steps, intentions, links or a short cue…")
                            .desired_rows(6)
                            .desired_width(f32::INFINITY),
                    );
                    if let Some(error) = &state.error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(error).size(12.0).color(palette.danger));
                    }
                });
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save routine").clicked() {
                    action = RoutineEditorAction::Save(state.build_draft());
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = RoutineEditorAction::Cancel;
                }
            });
        });
    if matches!(action, RoutineEditorAction::None) && modal.should_close() {
        action = RoutineEditorAction::Cancel;
    }
    action
}
