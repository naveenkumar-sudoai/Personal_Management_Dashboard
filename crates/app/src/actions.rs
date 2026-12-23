//! Task, organizer, and startup mutations requested by the UI.

use pcc_core::{PLANNING_MODULE, PccError};
use pcc_life::{GoalId, ProjectId};
use pcc_tasks::{CompleteTaskOutcome, Task, TaskDraft, TaskId, TaskListId};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::organizer::OrganizerAction;
use crate::sound::SoundEffect;
use crate::state::{PlanningView, ToastKind, error_text, now_utc};
use crate::task_editor::TaskEditorState;

impl PccApp {
    pub(crate) fn invalidate_data(&mut self) {
        self.data_version = self.data_version.wrapping_add(1);
    }

    pub(crate) fn invalidate_tasks(&mut self) {
        self.invalidate_data();
    }

    pub(crate) fn preferred_new_task_list(&self) -> Option<TaskListId> {
        if self.current_module == PLANNING_MODULE
            && let PlanningView::List(list_id) = self.planning.view
            && self.summary.lists.iter().any(|list| list.id == list_id)
        {
            return Some(list_id);
        }
        self.summary.default_list_id
    }

    pub(crate) fn go_to_planning(&mut self, view: PlanningView) {
        self.planning.mode = crate::state::PlanningMode::Tasks;
        self.planning.view = view;
        self.planning.loaded_key = None;
        self.navigate_to(PLANNING_MODULE);
    }

    pub(crate) fn open_new_task(&mut self) {
        let Some(list_id) = self.preferred_new_task_list() else {
            self.toast(
                ToastKind::Error,
                "No task list is available. Create a list before adding a task.",
            );
            return;
        };
        self.search.close();
        self.organizer = None;
        self.confirm = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.task_editor = Some(TaskEditorState::new(list_id));
    }

    pub(crate) fn open_task(&mut self, task_id: TaskId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.tasks.task(task_id)
        };
        match result {
            Ok(Some(task)) => self.open_editor_for(&task),
            Ok(None) => self.toast(ToastKind::Error, "That task no longer exists."),
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not open the task: {error}"),
            ),
        }
    }

    pub(crate) fn open_editor_for(&mut self, task: &Task) {
        self.search.close();
        self.organizer = None;
        self.confirm = None;
        self.milestone_editor = None;
        self.goal_editor = None;
        let goal_id = self
            .workspace
            .as_ref()
            .ok()
            .and_then(|workspace| workspace.goals.goals_for_task(task.id).ok())
            .and_then(|goals| goals.into_iter().next())
            .map(|goal| goal.id);
        let project_id = self
            .workspace
            .as_ref()
            .ok()
            .and_then(|workspace| workspace.projects.projects_for_task(task.id).ok())
            .and_then(|projects| projects.into_iter().next())
            .map(|project| project.id);
        self.task_editor = Some(TaskEditorState::from_task(task, goal_id, project_id));
    }

    pub(crate) fn save_task_from_editor(
        &mut self,
        draft: TaskDraft,
        goal_id: Option<GoalId>,
        project_id: Option<ProjectId>,
    ) {
        let task_id = self.task_editor.as_ref().and_then(|editor| editor.task_id);
        let created = task_id.is_none();
        let result = if let Ok(workspace) = &self.workspace {
            (|| -> pcc_core::Result<(TaskId, &'static str, Vec<String>)> {
                let now = now_utc();
                let saved = match task_id {
                    Some(id) => workspace.tasks.update_task(id, draft, now)?,
                    None => workspace.tasks.create_task(draft, now)?,
                };
                let mut link_errors = Vec::new();
                if let Err(error) = workspace.goals.set_task_goal(saved.id, goal_id, now) {
                    link_errors.push(format!("goal: {error}"));
                }
                if let Err(error) = workspace
                    .projects
                    .set_task_project(saved.id, project_id, now)
                {
                    link_errors.push(format!("project: {error}"));
                }
                let message = if task_id.is_some() {
                    "Task updated."
                } else {
                    "Task added."
                };
                Ok((saved.id, message, link_errors))
            })()
        } else {
            if let Some(editor) = self.task_editor.as_mut() {
                editor.error = Some("The database is unavailable.".to_owned());
            }
            return;
        };
        match result {
            Ok((_saved_id, message, link_errors)) if link_errors.is_empty() => {
                self.task_editor = None;
                self.invalidate_tasks();
                self.play_sound(if created {
                    SoundEffect::TaskCreated
                } else {
                    SoundEffect::Success
                });
                self.toast(ToastKind::Success, message);
            }
            Ok((saved_id, _, link_errors)) => {
                // The task itself is saved. Keep the editor on the same task ID
                // so retrying cannot create a duplicate.
                let detail = link_errors.join("; ");
                if let Some(editor) = self.task_editor.as_mut() {
                    editor.task_id = Some(saved_id);
                    editor.error = Some(format!(
                        "The task was saved, but some links could not be updated: {detail}"
                    ));
                } else {
                    self.toast(
                        ToastKind::Error,
                        format!("Task saved, but some links could not be updated: {detail}"),
                    );
                }
                self.invalidate_data();
            }
            Err(error) => {
                if let Some(editor) = self.task_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_task(&mut self, task: &Task) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.confirm = Some(ConfirmDialog::delete_task(task));
    }

    pub(crate) fn set_task_completed(&mut self, task_id: TaskId, completed: bool) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .tasks
                .set_completed(task_id, completed, now_utc(), self.current_date)
        };
        match result {
            Ok(CompleteTaskOutcome { next_task, .. }) => {
                self.invalidate_tasks();
                if completed {
                    self.play_sound(SoundEffect::TaskComplete);
                }
                if !completed {
                    self.toast(ToastKind::Info, "Task reopened.");
                } else if next_task.is_some() {
                    self.toast(
                        ToastKind::Success,
                        "Task completed. The next occurrence is scheduled.",
                    );
                } else {
                    self.toast(ToastKind::Success, "Task completed.");
                }
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn bulk_set_tasks_completed(&mut self, completed: bool) {
        let ids: Vec<TaskId> = self.planning.bulk_selected.iter().copied().collect();
        if ids.is_empty() {
            return;
        }
        let mut succeeded = 0usize;
        let mut errors = Vec::new();
        for id in ids {
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                workspace
                    .tasks
                    .set_completed(id, completed, now_utc(), self.current_date)
            };
            match result {
                Ok(_) => succeeded += 1,
                Err(error) => errors.push(format!("{id}: {error}")),
            }
        }
        if succeeded > 0 {
            self.planning.bulk_selected.clear();
            self.invalidate_tasks();
            if completed {
                self.play_sound(SoundEffect::TaskComplete);
            }
        }
        if errors.is_empty() {
            self.toast(
                ToastKind::Success,
                if completed {
                    format!("{succeeded} tasks completed.")
                } else {
                    format!("{succeeded} tasks reopened.")
                },
            );
        } else {
            self.toast(
                ToastKind::Error,
                format!(
                    "{succeeded} changed; {} failed: {}",
                    errors.len(),
                    errors.join("; ")
                ),
            );
        }
    }

    pub(crate) fn ask_bulk_delete_tasks(&mut self) {
        let selected: Vec<Task> = self
            .planning
            .tasks
            .iter()
            .filter(|task| self.planning.bulk_selected.contains(&task.id))
            .cloned()
            .collect();
        if selected.is_empty() {
            self.toast(ToastKind::Info, "Select at least one task first.");
            return;
        }
        self.confirm = Some(ConfirmDialog::delete_tasks(&selected));
    }

    pub(crate) fn delete_tasks(&mut self, ids: Vec<TaskId>) {
        let mut succeeded = 0usize;
        let mut errors = Vec::new();
        for id in ids {
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                workspace.tasks.delete_task(id)
            };
            match result {
                Ok(()) => succeeded += 1,
                Err(error) => errors.push(format!("{id}: {error}")),
            }
        }
        if succeeded > 0 {
            self.planning.bulk_selected.clear();
            self.invalidate_tasks();
        }
        if errors.is_empty() {
            self.confirm = None;
            self.toast(ToastKind::Success, format!("{succeeded} tasks deleted."));
        } else if let Some(confirm) = self.confirm.as_mut() {
            confirm.error = Some(format!(
                "{succeeded} deleted; {} failed: {}",
                errors.len(),
                errors.join("; ")
            ));
        }
    }

    pub(crate) fn delete_task(&mut self, task_id: TaskId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.tasks.delete_task(task_id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_tasks();
                self.toast(ToastKind::Success, "Task deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn quick_capture(&mut self) -> bool {
        let title = self.home.quick_capture.trim().to_owned();
        if title.is_empty() {
            self.toast(ToastKind::Info, "Type a task title first.");
            return false;
        }
        let Some(list_id) = self.summary.default_list_id else {
            self.toast(
                ToastKind::Error,
                "The default Inbox list is missing. Restore a backup or repair settings.",
            );
            return false;
        };
        let result = {
            let Ok(workspace) = &self.workspace else {
                return false;
            };
            workspace
                .tasks
                .create_task(TaskDraft::new_with_title(list_id, title), now_utc())
        };
        match result {
            Ok(_) => {
                self.home.quick_capture.clear();
                self.invalidate_tasks();
                self.toast(ToastKind::Success, "Task added to Inbox.");
                true
            }
            Err(error) => {
                self.toast(ToastKind::Error, error.to_string());
                false
            }
        }
    }

    pub(crate) fn handle_organizer_action(&mut self, action: OrganizerAction) {
        let Some(mut state) = self.organizer.take() else {
            return;
        };
        let mut keep_open = true;

        match action {
            OrganizerAction::None => {}
            OrganizerAction::Cancel => {
                keep_open = false;
            }
            OrganizerAction::CreateList { name, color } => {
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.create_list(&name, &color, now_utc()),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(_) => {
                        state.new_list_name.clear();
                        state.error = None;
                        self.invalidate_tasks();
                    }
                    Err(error) => state.error = Some(error.to_string()),
                }
            }
            OrganizerAction::RenameList { id, name } => {
                let color = self
                    .summary
                    .lists
                    .iter()
                    .find(|list| list.id == id)
                    .map(|list| list.color.clone())
                    .unwrap_or_default();
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.update_list(id, &name, &color, now_utc()),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(_) => {
                        state.editing_list = None;
                        state.error = None;
                        self.invalidate_tasks();
                    }
                    Err(error) => state.error = Some(error.to_string()),
                }
            }
            OrganizerAction::DeleteList(id) => {
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.delete_list(id),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(()) => {
                        state.pending_delete = None;
                        state.error = None;
                        self.invalidate_tasks();
                        self.toast(ToastKind::Success, "List deleted.");
                    }
                    Err(error) => {
                        state.pending_delete = None;
                        state.error = Some(error.to_string());
                    }
                }
            }
            OrganizerAction::CreateCategory(name) => {
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.create_category(&name, now_utc()),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(_) => {
                        state.new_category_name.clear();
                        state.error = None;
                        self.invalidate_tasks();
                    }
                    Err(error) => state.error = Some(error.to_string()),
                }
            }
            OrganizerAction::RenameCategory { id, name } => {
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.update_category(id, &name, now_utc()),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(_) => {
                        state.editing_category = None;
                        state.error = None;
                        self.invalidate_tasks();
                    }
                    Err(error) => state.error = Some(error.to_string()),
                }
            }
            OrganizerAction::DeleteCategory(id) => {
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.delete_category(id),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(()) => {
                        state.pending_delete = None;
                        state.error = None;
                        self.invalidate_tasks();
                        self.toast(
                            ToastKind::Success,
                            "Category deleted. Its tasks are now uncategorised.",
                        );
                    }
                    Err(error) => {
                        state.pending_delete = None;
                        state.error = Some(error.to_string());
                    }
                }
            }
            OrganizerAction::RenameTag { old, new } => {
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.rename_tag(&old, &new),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(()) => {
                        state.editing_tag = None;
                        state.pending_delete = None;
                        state.error = None;
                        self.invalidate_tasks();
                        self.toast(ToastKind::Success, "Tag renamed.");
                    }
                    Err(error) => state.error = Some(error.to_string()),
                }
            }
            OrganizerAction::DeleteTag(name) => {
                let result = match &self.workspace {
                    Ok(workspace) => workspace.tasks.delete_tag(&name),
                    Err(error) => Err(PccError::internal(error.clone())),
                };
                match result {
                    Ok(()) => {
                        state.pending_delete = None;
                        state.editing_tag = None;
                        state.error = None;
                        self.invalidate_tasks();
                        self.toast(
                            ToastKind::Success,
                            "Tag deleted from tasks and journal entries.",
                        );
                    }
                    Err(error) => {
                        state.pending_delete = None;
                        state.error = Some(error.to_string());
                    }
                }
            }
        }

        if keep_open {
            self.organizer = Some(state);
        }
    }

    pub(crate) fn set_startup_enabled(&mut self, enabled: bool) {
        let result = (|| -> pcc_core::Result<()> {
            let service = self
                .startup_service
                .as_ref()
                .map_err(|error| PccError::integration(error.clone()))?;
            let executable = self
                .install_layout
                .as_ref()
                .map(|layout| layout.current_executable())
                .or_else(|| std::env::current_exe().ok())
                .ok_or_else(|| {
                    PccError::integration("Could not resolve the application executable.")
                })?;
            if enabled {
                service.enable(&executable)
            } else {
                service.disable()
            }
        })();

        match result {
            Ok(()) => {
                self.config.startup.launch_at_login = enabled;
                self.startup_error = None;
                self.mark_config_dirty();
                self.refresh_startup_status();
                self.toast(
                    ToastKind::Success,
                    if enabled {
                        "Launch at login enabled."
                    } else {
                        "Launch at login disabled."
                    },
                );
            }
            Err(error) => {
                self.startup_error = Some(error.to_string());
                self.toast(ToastKind::Error, error.to_string());
            }
        }
    }

    fn refresh_startup_status(&mut self) {
        self.startup_status = match &self.startup_service {
            Ok(service) => service.status().map_err(error_text),
            Err(error) => Err(error.clone()),
        };
    }
}
