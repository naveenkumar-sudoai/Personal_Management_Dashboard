//! Project and project-milestone modal forms.

use chrono::NaiveDate;
use eframe::egui::{self, Align, Context, Id, Layout, RichText, TextEdit};
use pcc_life::{
    Project, ProjectDraft, ProjectId, ProjectMilestone, ProjectMilestoneDraft, ProjectMilestoneId,
    ProjectStatus,
};

use crate::theme::Palette;
use crate::ui;

/// Result of rendering a project form.
pub(crate) enum ProjectEditorAction {
    None,
    Cancel,
    Save(ProjectDraft),
}

/// Editable project form state.
pub(crate) struct ProjectEditorState {
    pub(crate) project_id: Option<ProjectId>,
    pub(crate) draft: ProjectDraft,
    pub(crate) start_text: String,
    pub(crate) target_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_name: bool,
}

impl ProjectEditorState {
    pub(crate) fn new() -> Self {
        Self {
            project_id: None,
            draft: ProjectDraft::new(),
            start_text: String::new(),
            target_text: String::new(),
            error: None,
            focus_name: true,
        }
    }

    pub(crate) fn from_project(project: &Project) -> Self {
        Self {
            project_id: Some(project.id),
            draft: ProjectDraft {
                name: project.name.clone(),
                description: project.description.clone(),
                status: project.status,
                start_date: project.start_date,
                target_date: project.target_date,
                repo_path: project.repo_path.clone(),
                notes: project.notes.clone(),
            },
            start_text: project
                .start_date
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            target_text: project
                .target_date
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            error: None,
            focus_name: false,
        }
    }

    fn build_draft(&self) -> Result<ProjectDraft, String> {
        let mut draft = self.draft.clone();
        draft.start_date = parse_date(&self.start_text)?;
        draft.target_date = parse_date(&self.target_text)?;
        Ok(draft)
    }
}

fn parse_date(value: &str) -> Result<Option<NaiveDate>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Use a date in YYYY-MM-DD format, or clear the field.".to_owned())
}

/// Render the project modal and return the requested action.
pub(crate) fn show(
    ctx: &Context,
    state: &mut ProjectEditorState,
    palette: &Palette,
) -> ProjectEditorAction {
    let mut action = ProjectEditorAction::None;
    let modal = egui::Modal::new(Id::unique("project_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(720.0);
            let title = if state.project_id.is_some() {
                "Edit project"
            } else {
                "New project"
            };
            if ui::modal_header(
                ui,
                palette,
                title,
                Some("Local project record. Repository inspection is read-only and never runs Git mutations."),
            )
            .clicked()
            {
                action = ProjectEditorAction::Cancel;
            }
            ui.add_space(4.0);
            let max_height = (ctx.content_rect().height() - 190.0).max(280.0);
            egui::ScrollArea::vertical()
                .id_salt("project_editor_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui::field_label(ui, palette, "Name");
                    let name = ui.add(
                        TextEdit::singleline(&mut state.draft.name)
                            .hint_text("What are you building?")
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
                            .hint_text("A short summary")
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(8.0);
                    ui.columns(3, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Status");
                            egui::ComboBox::from_id_salt("project_editor_status")
                                .selected_text(state.draft.status.label())
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for status in ProjectStatus::ALL {
                                        ui.selectable_value(
                                            &mut state.draft.status,
                                            status,
                                            status.label(),
                                        );
                                    }
                                });
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Start (YYYY-MM-DD)");
                            ui.add(
                                TextEdit::singleline(&mut state.start_text)
                                    .hint_text("Optional")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                        columns[2].vertical(|ui| {
                            ui::field_label(ui, palette, "Target (YYYY-MM-DD)");
                            ui.add(
                                TextEdit::singleline(&mut state.target_text)
                                    .hint_text("Optional")
                                    .desired_width(f32::INFINITY),
                            );
                        });
                    });

                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Git repository path (optional)");
                    ui.add(
                        TextEdit::singleline(&mut state.draft.repo_path)
                            .hint_text("/home/you/code/project")
                            .desired_width(f32::INFINITY),
                    );
                    ui.label(
                        RichText::new(
                            "Use the repository root. Inspect explicitly from the project view; no fetch, commit or push is ever run.",
                        )
                        .size(10.5)
                        .color(palette.muted),
                    );

                    ui.add_space(8.0);
                    ui::field_label(ui, palette, "Notes (Markdown)");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.notes)
                            .hint_text("Decisions, scope, links, next steps…")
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
                if ui::primary_button(ui, palette, "Save project").clicked() {
                    match state.build_draft() {
                        Ok(draft) => action = ProjectEditorAction::Save(draft),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    action = ProjectEditorAction::Cancel;
                }
            });
        });
    if matches!(action, ProjectEditorAction::None) && modal.should_close() {
        action = ProjectEditorAction::Cancel;
    }
    action
}

/// Result of rendering a milestone form.
pub(crate) enum MilestoneEditorAction {
    None,
    Cancel,
    Save(ProjectMilestoneDraft),
}

/// Editable milestone form state.
pub(crate) struct ProjectMilestoneEditorState {
    pub(crate) project_id: ProjectId,
    pub(crate) milestone_id: Option<ProjectMilestoneId>,
    pub(crate) draft: ProjectMilestoneDraft,
    pub(crate) due_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_title: bool,
}

impl ProjectMilestoneEditorState {
    pub(crate) fn new(project_id: ProjectId) -> Self {
        Self {
            project_id,
            milestone_id: None,
            draft: ProjectMilestoneDraft::default(),
            due_text: String::new(),
            error: None,
            focus_title: true,
        }
    }

    pub(crate) fn from_milestone(milestone: &ProjectMilestone) -> Self {
        Self {
            project_id: milestone.project_id,
            milestone_id: Some(milestone.id),
            draft: ProjectMilestoneDraft {
                title: milestone.title.clone(),
                notes: milestone.notes.clone(),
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

    fn build_draft(&self) -> Result<ProjectMilestoneDraft, String> {
        let mut draft = self.draft.clone();
        draft.due_date = parse_date(&self.due_text)?;
        Ok(draft)
    }
}

/// Render the milestone modal and return the requested action.
pub(crate) fn show_milestone(
    ctx: &Context,
    state: &mut ProjectMilestoneEditorState,
    palette: &Palette,
) -> MilestoneEditorAction {
    let mut action = MilestoneEditorAction::None;
    let modal = egui::Modal::new(Id::unique("project_milestone_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(620.0);
            let title = if state.milestone_id.is_some() {
                "Edit milestone"
            } else {
                "New project milestone"
            };
            if ui::modal_header(ui, palette, title, None).clicked() {
                action = MilestoneEditorAction::Cancel;
            }
            ui.add_space(4.0);
            ui::field_label(ui, palette, "Title");
            let response = ui.add(
                TextEdit::singleline(&mut state.draft.title)
                    .hint_text("What needs to be true?")
                    .desired_width(f32::INFINITY),
            );
            if state.focus_title {
                response.request_focus();
                state.focus_title = false;
            }
            ui.add_space(8.0);
            ui::field_label(ui, palette, "Due date (YYYY-MM-DD)");
            ui.add(
                TextEdit::singleline(&mut state.due_text)
                    .hint_text("Optional")
                    .desired_width(180.0),
            );
            ui.add_space(8.0);
            ui::field_label(ui, palette, "Notes");
            ui.add(
                TextEdit::multiline(&mut state.draft.notes)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY),
            );
            if let Some(error) = &state.error {
                ui.add_space(8.0);
                ui.label(RichText::new(error).size(12.0).color(palette.danger));
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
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
