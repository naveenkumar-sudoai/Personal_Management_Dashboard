//! Task creation/editing modal.

use chrono::{DateTime, NaiveDate, Utc};
use eframe::egui::{self, Align, Context, Id, Key, Layout, Modifiers, RichText, TextEdit};
use pcc_life::{Goal, GoalId, Project, ProjectId};
use pcc_tasks::{
    SubtaskDraft, Task, TaskCategory, TaskDraft, TaskList, TaskPriority, TaskRecurrence,
};

use crate::formatting;
use crate::theme::Palette;
use crate::ui;

/// Result of rendering the editor.
pub(crate) enum TaskEditorAction {
    /// Keep the editor open.
    None,
    /// Discard and close.
    Cancel,
    /// Save the validated draft.
    Save(TaskDraft),
}

/// Editable form state.
pub(crate) struct TaskEditorState {
    pub(crate) task_id: Option<pcc_tasks::TaskId>,
    pub(crate) goal_id: Option<GoalId>,
    pub(crate) project_id: Option<ProjectId>,
    pub(crate) completed_at: Option<DateTime<Utc>>,
    pub(crate) draft: TaskDraft,
    pub(crate) due_text: String,
    pub(crate) tags_text: String,
    pub(crate) error: Option<String>,
    pub(crate) focus_title: bool,
    pub(crate) focus_subtask: Option<usize>,
}

impl TaskEditorState {
    /// Start a new task editor.
    pub(crate) fn new(list_id: pcc_tasks::TaskListId) -> Self {
        Self {
            task_id: None,
            goal_id: None,
            project_id: None,
            completed_at: None,
            draft: TaskDraft::new(list_id),
            due_text: String::new(),
            tags_text: String::new(),
            error: None,
            focus_title: true,
            focus_subtask: None,
        }
    }

    /// Start editing an existing task.
    pub(crate) fn from_task(
        task: &Task,
        goal_id: Option<GoalId>,
        project_id: Option<ProjectId>,
    ) -> Self {
        Self {
            task_id: Some(task.id),
            goal_id,
            project_id,
            completed_at: task.completed_at,
            draft: TaskDraft::from_task(task),
            due_text: task
                .due_date
                .map(|date| date.format("%Y-%m-%d").to_string())
                .unwrap_or_default(),
            tags_text: task.tags.join(", "),
            error: None,
            focus_title: false,
            focus_subtask: None,
        }
    }

    fn build_draft(&self) -> Result<TaskDraft, String> {
        let due_date = parse_due_text(&self.due_text)?;
        let mut draft = self.draft.clone();
        draft.due_date = due_date;
        draft.tags = self
            .tags_text
            .split(',')
            .map(str::trim)
            .filter(|tag| !tag.is_empty())
            .map(str::to_owned)
            .collect();
        Ok(draft)
    }
}

fn parse_due_text(value: &str) -> Result<Option<NaiveDate>, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| "Use a due date in YYYY-MM-DD format, or clear the field.".to_owned())
}

/// Render the modal and return the requested action.
// The editor intentionally receives all native lookup sources so its own combo
// boxes can be rendered without coupling it to application state.
#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    ctx: &Context,
    state: &mut TaskEditorState,
    lists: &[TaskList],
    categories: &[TaskCategory],
    goals: &[Goal],
    projects: &[Project],
    palette: &Palette,
    today: NaiveDate,
) -> TaskEditorAction {
    let mut action = TaskEditorAction::None;
    let modal = egui::Modal::new(Id::unique("task_editor_modal"))
        .frame(ui::modal_frame(palette))
        .show(ctx, |ui| {
            ui.set_width(680.0);
            let title = if state.task_id.is_some() {
                "Edit task"
            } else {
                "New task"
            };
            let subtitle = if let Some(completed_at) = state.completed_at {
                Some(format!(
                    "Completed {}. Editing keeps it in history.",
                    formatting::local_timestamp(completed_at)
                ))
            } else {
                Some("Stored locally. Nothing is sent to a network service.".to_owned())
            };
            if ui::modal_header(ui, palette, title, subtitle.as_deref()).clicked() {
                action = TaskEditorAction::Cancel;
            }
            ui.add_space(2.0);

            let max_height = (ctx.content_rect().height() - 190.0).max(260.0);
            egui::ScrollArea::vertical()
                .id_salt("task_editor_scroll")
                .max_height(max_height)
                .show(ui, |ui| {
                    ui::field_label(ui, palette, "Title");
                    let title_response = ui.add(
                        TextEdit::singleline(&mut state.draft.title)
                            .hint_text("What needs to be done?")
                            .desired_width(f32::INFINITY),
                    );
                    if state.focus_title {
                        title_response.request_focus();
                        state.focus_title = false;
                    }

                    ui.add_space(10.0);
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "List");
                            let selected = lists
                                .iter()
                                .find(|list| list.id == state.draft.list_id)
                                .map(|list| list.name.clone())
                                .unwrap_or_else(|| "Choose a list".to_owned());
                            egui::ComboBox::from_id_salt("task_editor_list")
                                .selected_text(selected)
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for list in lists {
                                        ui.selectable_value(
                                            &mut state.draft.list_id,
                                            list.id,
                                            list.name.as_str(),
                                        );
                                    }
                                });
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Category");
                            let selected = state
                                .draft
                                .category_id
                                .and_then(|id| {
                                    categories
                                        .iter()
                                        .find(|category| category.id == id)
                                        .map(|category| category.name.clone())
                                })
                                .unwrap_or_else(|| "No category".to_owned());
                            egui::ComboBox::from_id_salt("task_editor_category")
                                .selected_text(selected)
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut state.draft.category_id,
                                        None,
                                        "No category",
                                    );
                                    for category in categories {
                                        ui.selectable_value(
                                            &mut state.draft.category_id,
                                            Some(category.id),
                                            category.name.as_str(),
                                        );
                                    }
                                });
                        });
                    });

                    ui.add_space(10.0);
                    ui.columns(2, |columns| {
                        columns[0].vertical(|ui| {
                            ui::field_label(ui, palette, "Priority");
                            egui::ComboBox::from_id_salt("task_editor_priority")
                                .selected_text(state.draft.priority.label())
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for priority in TaskPriority::ALL {
                                        ui.selectable_value(
                                            &mut state.draft.priority,
                                            priority,
                                            priority.label(),
                                        );
                                    }
                                });
                        });
                        columns[1].vertical(|ui| {
                            ui::field_label(ui, palette, "Repeat");
                            egui::ComboBox::from_id_salt("task_editor_recurrence")
                                .selected_text(state.draft.recurrence.label())
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for recurrence in TaskRecurrence::ALL {
                                        ui.selectable_value(
                                            &mut state.draft.recurrence,
                                            recurrence,
                                            recurrence.label(),
                                        );
                                    }
                                });
                        });
                    });

                    ui.add_space(10.0);
                    ui::field_label(ui, palette, "Goal");
                    let goal_label = state
                        .goal_id
                        .and_then(|id| goals.iter().find(|goal| goal.id == id))
                        .map(|goal| format!("{} ({})", goal.title, goal.status.label()))
                        .unwrap_or_else(|| "No goal".to_owned());
                    egui::ComboBox::from_id_salt("task_editor_goal")
                        .selected_text(goal_label)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.goal_id, None, "No goal");
                            for goal in goals {
                                ui.selectable_value(
                                    &mut state.goal_id,
                                    Some(goal.id),
                                    format!("{} ({})", goal.title, goal.status.label()),
                                );
                            }
                        });

                    ui.add_space(10.0);
                    ui::field_label(ui, palette, "Project");
                    let project_label = state
                        .project_id
                        .and_then(|id| projects.iter().find(|project| project.id == id))
                        .map(|project| format!("{} ({})", project.name, project.status.label()))
                        .unwrap_or_else(|| "No project".to_owned());
                    egui::ComboBox::from_id_salt("task_editor_project")
                        .selected_text(project_label)
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut state.project_id, None, "No project");
                            for project in projects {
                                ui.selectable_value(
                                    &mut state.project_id,
                                    Some(project.id),
                                    format!("{} ({})", project.name, project.status.label()),
                                );
                            }
                        });

                    ui.add_space(10.0);
                    ui::field_label(ui, palette, "Due date");
                    ui.horizontal(|ui| {
                        let due_response = ui.add(
                            TextEdit::singleline(&mut state.due_text)
                                .hint_text("YYYY-MM-DD")
                                .desired_width(150.0),
                        );
                        if ui.small_button("Today").clicked() {
                            state.due_text = today.format("%Y-%m-%d").to_string();
                        }
                        if ui.small_button("Tomorrow").clicked() {
                            state.due_text = today
                                .succ_opt()
                                .unwrap_or(today)
                                .format("%Y-%m-%d")
                                .to_string();
                        }
                        if ui.small_button("Clear").clicked() {
                            state.due_text.clear();
                        }
                        let _ = due_response;
                    });
                    match parse_due_text(&state.due_text) {
                        Ok(Some(date)) => {
                            ui.label(
                                RichText::new(date.format("%A, %d %B %Y").to_string())
                                    .size(11.5)
                                    .color(palette.muted),
                            );
                        }
                        Ok(None) => {
                            ui.label(
                                RichText::new("No due date.")
                                    .size(11.5)
                                    .color(palette.muted),
                            );
                        }
                        Err(message) => {
                            ui.label(RichText::new(message).size(11.5).color(palette.danger));
                        }
                    }
                    if state.draft.recurrence.is_recurring() && state.due_text.trim().is_empty() {
                        ui.label(
                            RichText::new("A repeating task needs a due date.")
                                .size(11.5)
                                .color(palette.warning),
                        );
                    }

                    ui.add_space(10.0);
                    ui::field_label(ui, palette, "Tags");
                    ui.add(
                        TextEdit::singleline(&mut state.tags_text)
                            .hint_text("Comma-separated, for example work, urgent")
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(10.0);
                    ui::field_label(ui, palette, "Notes");
                    ui.add(
                        TextEdit::multiline(&mut state.draft.notes)
                            .hint_text("Context, links, next steps…")
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );

                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        ui::field_label(ui, palette, "Subtasks");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.small_button("+ Add subtask").clicked() {
                                state.draft.subtasks.push(SubtaskDraft {
                                    id: None,
                                    title: String::new(),
                                    completed: false,
                                });
                                state.focus_subtask = Some(state.draft.subtasks.len() - 1);
                            }
                        });
                    });
                    if state.draft.subtasks.is_empty() {
                        ui.label(
                            RichText::new(
                                "No subtasks. Add one only if it helps break down the task.",
                            )
                            .size(11.5)
                            .color(palette.muted),
                        );
                    }

                    let mut remove_index = None;
                    for (index, subtask) in state.draft.subtasks.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut subtask.completed, "");
                            let text_width = (ui.available_width() - 38.0).max(80.0);
                            let response = ui.add(
                                TextEdit::singleline(&mut subtask.title)
                                    .id(Id::unique(("task_editor_subtask", index)))
                                    .hint_text("Subtask")
                                    .desired_width(text_width),
                            );
                            if state.focus_subtask == Some(index) {
                                response.request_focus();
                                state.focus_subtask = None;
                            }
                            if ui
                                .small_button("✕")
                                .on_hover_text("Remove subtask")
                                .clicked()
                            {
                                remove_index = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove_index {
                        state.draft.subtasks.remove(index);
                    }

                    if let Some(error) = &state.error {
                        ui.add_space(10.0);
                        egui::Frame::new()
                            .fill(palette.warning.gamma_multiply(0.12))
                            .corner_radius(egui::CornerRadius::same(8))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.label(RichText::new(error).size(12.0).color(palette.danger));
                            });
                    }
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            let mut save_clicked = false;
            let mut cancel_clicked = false;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui::primary_button(ui, palette, "Save task").clicked() {
                    save_clicked = true;
                }
                if ui::secondary_button(ui, "Cancel").clicked() {
                    cancel_clicked = true;
                }
                ui.label(
                    RichText::new("Ctrl+Enter saves")
                        .size(10.5)
                        .color(palette.muted),
                );
            });

            if save_clicked
                || ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Enter))
            {
                match state.build_draft() {
                    Ok(draft) => {
                        state.error = None;
                        action = TaskEditorAction::Save(draft);
                    }
                    Err(message) => state.error = Some(message),
                }
            } else if cancel_clicked {
                action = TaskEditorAction::Cancel;
            }
        });

    if matches!(action, TaskEditorAction::None)
        && !egui::Popup::is_any_open(ctx)
        && ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape))
    {
        action = TaskEditorAction::Cancel;
    }

    // Do not close on backdrop click: accidental clicks should not discard a
    // partially written task. Escape, Cancel and the close button are explicit.
    let _ = modal;
    action
}
