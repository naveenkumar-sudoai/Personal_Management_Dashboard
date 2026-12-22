//! Goal and milestone creation/editing modals.

use chrono::NaiveDate;
use eframe::egui::{self, Align, Context, Id, Layout, RichText, TextEdit};
use pcc_life::{Goal, GoalDraft, GoalHorizon, GoalId, Milestone, MilestoneDraft, MilestoneId};

use crate::theme::Palette;
use crate::ui;

/// Result of rendering the goal editor.
pub(crate) enum GoalEditorAction {
    /// Keep the editor open.
    None,
    /// Discard and close.
    Cancel,
    /// Save the validated draft.
    Save(GoalDraft),
}

/// Editable goal form state.
pub(crate) struct GoalEditorState {
    pub(crate) goal_id: Option<GoalId>,
    pub(crate) draft: GoalDraft,
    pub(crate) target_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_title: bool,
}

impl GoalEditorState {
    /// Start a new goal editor.
    pub(crate) fn new() -> Self {
        Self {
            goal_id: None,
            draft: GoalDraft::new(),
            target_text: String::new(),
            error: None,
            focus_title: true,
        }
    }

    /// Start editing an existing goal.
    pub(crate) fn from_goal(goal: &Goal) -> Self {
        Self {
            goal_id: Some(goal.id),
            draft: GoalDraft {
                title: goal.title.clone(),
                description: goal.description.clone(),
                horizon: goal.horizon,
                target_date: goal.target_date,
            },
            target_text: goal
                .target_date
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            error: None,
            focus_title: false,
        }
    }

    fn build_draft(&self) -> Result<GoalDraft, String> {
        let mut draft = self.draft.clone();
        draft.target_date = parse_date_text(&self.target_text)?;
        Ok(draft)
    }
}

/// Result of rendering the milestone editor.
pub(crate) enum MilestoneEditorAction {
    /// Keep the editor open.
    None,
    /// Discard and close.
    Cancel,
    /// Save the validated draft.
    Save(MilestoneDraft),
}

/// Editable milestone form state.
pub(crate) struct MilestoneEditorState {
    pub(crate) goal_id: GoalId,
    pub(crate) milestone_id: Option<MilestoneId>,
    pub(crate) draft: MilestoneDraft,
    pub(crate) due_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_title: bool,
}

impl MilestoneEditorState {
    /// Start a new milestone for a goal.
    pub(crate) fn new(goal_id: GoalId) -> Self {
        Self {
            goal_id,
            milestone_id: None,
            draft: MilestoneDraft {
                title: String::new(),
                due_date: None,
            },
            due_text: String::new(),
            error: None,
            focus_title: true,
        }
    }

    /// Start editing an existing milestone.
    pub(crate) fn from_milestone(milestone: &Milestone) -> Self {
        Self {
            goal_id: milestone.goal_id,
            milestone_id: Some(milestone.id),
            draft: MilestoneDraft {
                title: milestone.title.clone(),
                due_date: milestone.due_date,
            },
            due_text: milestone
                .due_date
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            error: None,
            focus_title: false,
        }
    }

    fn build_draft(&self) -> Result<MilestoneDraft, String> {
        let mut draft = self.draft.clone();
        draft.due_date = parse_date_text(&self.due_text)?;
        Ok(draft)
    }
}

fn parse_date_text(value: &str) -> Result<Option<NaiveDate>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Use a date in YYYY-MM-DD format, or clear the field.".to_owned())
}

/// Render the goal modal and return the requested action.
pub(crate) fn show_goal(
    ctx: &Context,
    state: &mut GoalEditorState,
    palette: &Palette,
) -> GoalEditorAction {
    let mut action = GoalEditorAction::None;
    let modal = egui::Modal::new(Id::unique("goal_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(620.0);
            let title = if state.goal_id.is_some() {
                "Edit goal"
            } else {
                "New goal"
            };
            if ui::modal_header(
                ui,
                palette,
                title,
                Some("A goal is independent of tasks and can have its own milestones."),
            )
            .clicked()
            {
                action = GoalEditorAction::Cancel;
            }
            ui.add_space(4.0);
            ui::field_label(ui, palette, "Title");
            let title_response = ui.add(
                TextEdit::singleline(&mut state.draft.title)
                    .hint_text("What do you want to achieve?")
                    .desired_width(f32::INFINITY),
            );
            if state.focus_title {
                title_response.request_focus();
                state.focus_title = false;
            }
            ui.add_space(8.0);
            ui::field_label(ui, palette, "Description");
            ui.add(
                TextEdit::multiline(&mut state.draft.description)
                    .hint_text("Why does this matter, and what does done look like?")
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            ui.add_space(8.0);
            ui.columns(2, |columns| {
                columns[0].vertical(|ui| {
                    ui::field_label(ui, palette, "Horizon");
                    egui::ComboBox::from_id_salt("goal_editor_horizon")
                        .selected_text(state.draft.horizon.label())
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for horizon in GoalHorizon::ALL {
                                ui.selectable_value(
                                    &mut state.draft.horizon,
                                    horizon,
                                    horizon.label(),
                                );
                            }
                        });
                });
                columns[1].vertical(|ui| {
                    ui::field_label(ui, palette, "Target date (YYYY-MM-DD)");
                    ui.add(
                        TextEdit::singleline(&mut state.target_text)
                            .hint_text("Optional")
                            .desired_width(f32::INFINITY),
                    );
                });
            });
            if let Some(error) = &state.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save goal").clicked() {
                    match state.build_draft() {
                        Ok(draft) => action = GoalEditorAction::Save(draft),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = GoalEditorAction::Cancel;
                }
            });
        });

    if matches!(action, GoalEditorAction::None) && modal.should_close() {
        action = GoalEditorAction::Cancel;
    }
    action
}

/// Render the milestone modal and return the requested action.
pub(crate) fn show_milestone(
    ctx: &Context,
    state: &mut MilestoneEditorState,
    palette: &Palette,
) -> MilestoneEditorAction {
    let mut action = MilestoneEditorAction::None;
    let modal = egui::Modal::new(Id::unique("milestone_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(520.0);
            let title = if state.milestone_id.is_some() {
                "Edit milestone"
            } else {
                "New milestone"
            };
            if ui::modal_header(ui, palette, title, None).clicked() {
                action = MilestoneEditorAction::Cancel;
            }
            ui.add_space(4.0);
            ui::field_label(ui, palette, "Title");
            let title_response = ui.add(
                TextEdit::singleline(&mut state.draft.title)
                    .hint_text("A measurable step")
                    .desired_width(f32::INFINITY),
            );
            if state.focus_title {
                title_response.request_focus();
                state.focus_title = false;
            }
            ui.add_space(8.0);
            ui::field_label(ui, palette, "Due date (YYYY-MM-DD)");
            ui.add(
                TextEdit::singleline(&mut state.due_text)
                    .hint_text("Optional")
                    .desired_width(f32::INFINITY),
            );
            if let Some(error) = &state.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save milestone").clicked() {
                    match state.build_draft() {
                        Ok(draft) => action = MilestoneEditorAction::Save(draft),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = MilestoneEditorAction::Cancel;
                }
            });
        });

    if matches!(action, MilestoneEditorAction::None) && modal.should_close() {
        action = MilestoneEditorAction::Cancel;
    }
    action
}
