//! Project CRUD, status changes, timers, reset and read-only Git inspection.

use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;

use eframe::egui::Context;
use pcc_core::PROJECTS_MODULE;
use pcc_life::{
    Project, ProjectDraft, ProjectId, ProjectMilestone, ProjectMilestoneDraft, ProjectMilestoneId,
    ProjectSessionId, ProjectStatus,
};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::project_editor::{ProjectEditorState, ProjectMilestoneEditorState};
use crate::session_editor::SessionEditorState;
use crate::sound::SoundEffect;
use crate::state::{GitJob, ProjectGitState, ToastKind, now_utc};

impl PccApp {
    pub(crate) fn ensure_projects(&mut self) {
        if self.projects.loaded_version != Some(self.data_version) {
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                workspace.projects.projects(&Default::default())
            };
            match result {
                Ok(projects) => {
                    self.projects.projects = projects;
                    self.projects.loaded_version = Some(self.data_version);
                }
                Err(error) => self.toast(
                    ToastKind::Error,
                    format!("Could not load projects: {error}"),
                ),
            }
        }

        if let Some(selected) = self.projects.selected_id
            && !self
                .projects
                .projects
                .iter()
                .any(|project| project.id == selected)
        {
            self.projects.selected_id = None;
            self.projects.detail_key = None;
            self.projects.git = None;
        }
        if self.projects.selected_id.is_none() {
            self.projects.selected_id = self
                .projects
                .projects
                .iter()
                .find(|project| project.status == ProjectStatus::Active)
                .or_else(|| self.projects.projects.first())
                .map(|project| project.id);
            self.projects.detail_key = None;
            self.projects.git = None;
        }

        let Some(selected) = self.projects.selected_id else {
            self.projects.sessions.clear();
            self.projects.active_session = None;
            self.projects.paused_timer = None;
            self.projects.linked_tasks.clear();
            self.projects.wrapup = None;
            self.projects.detail_key = None;
            return;
        };
        if self.projects.detail_key == Some((selected, self.data_version)) {
            return;
        }
        let result = if let Ok(workspace) = &self.workspace {
            (|| -> pcc_core::Result<_> {
                // Old completed projects predate migration 15: capture a
                // wrap-up on first view, before reading the session list.
                let wrapup = workspace.projects.ensure_wrapup(selected, now_utc())?;
                let sessions = workspace.projects.sessions(selected)?;
                let active_session = workspace.projects.active_session()?;
                let paused_timer = workspace.projects.paused_timer()?;
                let task_ids = workspace.projects.linked_tasks(selected)?;
                let mut linked_tasks = Vec::new();
                for task_id in task_ids {
                    if let Some(task) = workspace.tasks.task(task_id)? {
                        linked_tasks.push(task);
                    }
                }
                Ok((sessions, active_session, paused_timer, linked_tasks, wrapup))
            })()
        } else {
            return;
        };
        match result {
            Ok((sessions, active_session, paused_timer, linked_tasks, wrapup)) => {
                self.projects.sessions = sessions;
                self.projects.active_session = active_session;
                self.projects.paused_timer = paused_timer;
                self.projects.linked_tasks = linked_tasks;
                self.projects.wrapup = wrapup;
                self.projects.detail_key = Some((selected, self.data_version));
            }
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not load project detail: {error}"),
            ),
        }
    }

    pub(crate) fn go_to_projects(&mut self, project_id: Option<ProjectId>) {
        if let Some(project_id) = project_id {
            self.projects.selected_id = Some(project_id);
            self.projects.detail_key = None;
            self.projects.git = None;
        }
        self.navigate_to(PROJECTS_MODULE);
    }

    pub(crate) fn select_project(&mut self, project_id: ProjectId) {
        if self.projects.selected_id != Some(project_id) {
            self.projects.selected_id = Some(project_id);
            self.projects.detail_key = None;
            self.projects.git = None;
        }
    }

    pub(crate) fn open_new_project(&mut self) {
        self.close_other_modals();
        self.project_editor = Some(ProjectEditorState::new());
    }

    pub(crate) fn open_project_editor(&mut self, project: &Project) {
        self.close_other_modals();
        self.project_editor = Some(ProjectEditorState::from_project(project));
    }

    pub(crate) fn save_project_from_editor(&mut self, draft: ProjectDraft) {
        let project_id = self
            .project_editor
            .as_ref()
            .and_then(|editor| editor.project_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.project_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match project_id {
                Some(id) => workspace
                    .projects
                    .update_project(id, draft, now_utc())
                    .map(|_| "Project updated."),
                None => workspace
                    .projects
                    .create_project(draft, now_utc())
                    .map(|_| "Project added."),
            }
        };
        match result {
            Ok(message) => {
                self.project_editor = None;
                self.invalidate_data();
                self.play_sound(SoundEffect::Success);
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.project_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_project(&mut self, project: &Project) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_project(project));
    }

    pub(crate) fn delete_project(&mut self, id: ProjectId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.delete_project(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                if self.projects.selected_id == Some(id) {
                    self.projects.selected_id = None;
                }
                self.invalidate_data();
                self.toast(ToastKind::Success, "Project deleted.");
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

    pub(crate) fn set_project_status(&mut self, id: ProjectId, status: ProjectStatus) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.set_status(id, status, now_utc())
        };
        match result {
            Ok(project) => {
                self.invalidate_data();
                if status == ProjectStatus::Completed {
                    self.play_sound(SoundEffect::TaskComplete);
                    if let Ok(workspace) = &self.workspace
                        && let Ok(Some(wrapup)) = workspace.projects.wrapup(project.id)
                    {
                        self.open_project_wrapup(wrapup);
                    }
                } else {
                    self.play_sound(SoundEffect::Success);
                }
                self.toast(
                    ToastKind::Success,
                    format!("Project marked {}.", status.label().to_lowercase()),
                );
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn open_project_milestone_editor(&mut self, project_id: ProjectId) {
        self.close_other_modals();
        self.project_milestone_editor = Some(ProjectMilestoneEditorState::new(project_id));
    }

    pub(crate) fn open_project_milestone_edit(&mut self, milestone: &ProjectMilestone) {
        self.close_other_modals();
        self.project_milestone_editor =
            Some(ProjectMilestoneEditorState::from_milestone(milestone));
    }

    pub(crate) fn save_project_milestone(&mut self, draft: ProjectMilestoneDraft) {
        let state = self
            .project_milestone_editor
            .as_ref()
            .map(|editor| (editor.project_id, editor.milestone_id));
        let Some((project_id, milestone_id)) = state else {
            return;
        };
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.project_milestone_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match milestone_id {
                Some(id) => workspace
                    .projects
                    .update_milestone(id, draft, now_utc())
                    .map(|_| "Milestone updated."),
                None => workspace
                    .projects
                    .add_milestone(project_id, draft, now_utc())
                    .map(|_| "Milestone added."),
            }
        };
        match result {
            Ok(message) => {
                self.project_milestone_editor = None;
                self.invalidate_data();
                self.play_sound(SoundEffect::Success);
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.project_milestone_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn set_project_milestone_completed(
        &mut self,
        id: ProjectMilestoneId,
        completed: bool,
    ) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .projects
                .set_milestone_completed(id, completed, now_utc())
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                if completed {
                    self.play_sound(SoundEffect::TaskComplete);
                }
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn ask_delete_project_milestone(&mut self, milestone: &ProjectMilestone) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_project_milestone(milestone));
    }

    pub(crate) fn delete_project_milestone(&mut self, id: ProjectMilestoneId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.delete_milestone(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Milestone deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn open_session_editor(&mut self, session: &pcc_life::ProjectSession) {
        self.close_other_modals();
        self.session_editor = Some(SessionEditorState::from_session(session));
    }

    pub(crate) fn save_project_session(
        &mut self,
        project_id: ProjectId,
        session_id: ProjectSessionId,
        started_at: chrono::DateTime<chrono::Utc>,
        ended_at: chrono::DateTime<chrono::Utc>,
        note: String,
    ) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.session_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            workspace
                .projects
                .update_session(project_id, session_id, started_at, ended_at, &note)
        };
        match result {
            Ok(_) => {
                self.session_editor = None;
                self.invalidate_data();
                self.play_sound(SoundEffect::Success);
                self.toast(ToastKind::Success, "Work session corrected.");
            }
            Err(error) => {
                if let Some(editor) = self.session_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn start_project_timer(&mut self, project_id: ProjectId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.start_session(project_id, "", now_utc())
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                self.play_sound(SoundEffect::TimerStart);
                self.toast(ToastKind::Success, "Timer started.");
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn stop_project_timer(&mut self, session_id: ProjectSessionId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.stop_session(session_id, now_utc())
        };
        match result {
            Ok(session) => {
                self.invalidate_data();
                self.play_sound(SoundEffect::TimerStop);
                let elapsed = session
                    .duration()
                    .map(format_duration)
                    .unwrap_or_else(|| "0m".to_owned());
                self.toast(ToastKind::Success, format!("Session recorded: {elapsed}."));
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn pause_project_timer(&mut self, session_id: ProjectSessionId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.pause_session(session_id, now_utc())
        };
        match result {
            Ok(session) => {
                self.invalidate_data();
                self.play_sound(SoundEffect::TimerPause);
                let elapsed = session
                    .duration()
                    .map(format_duration)
                    .unwrap_or_else(|| "0m".to_owned());
                self.toast(
                    ToastKind::Success,
                    format!("Timer paused: {elapsed} recorded."),
                );
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn resume_project_timer(&mut self) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.resume_paused_timer(now_utc())
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                self.play_sound(SoundEffect::TimerStart);
                self.toast(ToastKind::Success, "Timer resumed as a new segment.");
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn discard_paused_project_timer(&mut self) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.projects.discard_paused_timer()
        };
        match result {
            Ok(()) => {
                self.invalidate_data();
                self.toast(ToastKind::Success, "Paused timer discarded.");
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn start_git_inspection(&mut self, ctx: &Context, project_id: ProjectId) {
        if self.projects.git_job.is_some() {
            self.toast(ToastKind::Info, "A Git inspection is already running.");
            return;
        }
        let Some(project) = self
            .projects
            .projects
            .iter()
            .find(|project| project.id == project_id)
            .cloned()
        else {
            self.toast(ToastKind::Error, "That project could not be found.");
            return;
        };
        let path = project.repo_path.trim();
        if path.is_empty() {
            self.toast(
                ToastKind::Info,
                "Add a Git repository path in the project editor first.",
            );
            return;
        }
        let path = PathBuf::from(path);
        self.projects.git = Some(ProjectGitState {
            project_id,
            loading: true,
            inspection: None,
            error: None,
        });
        let (sender, receiver) = mpsc::channel();
        let handle = thread::spawn(move || {
            let result = pcc_integrations::inspect(&path).map_err(|error| error.to_string());
            let _ = sender.send(result);
        });
        self.projects.git_job = Some(GitJob {
            project_id,
            receiver,
            handle: Some(handle),
        });
        ctx.request_repaint();
    }

    pub(crate) fn poll_git_job(&mut self, ctx: &Context) {
        let result = match self
            .projects
            .git_job
            .as_ref()
            .map(|job| job.receiver.try_recv())
        {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => Some(Err(
                "The Git inspection worker stopped unexpectedly.".to_owned(),
            )),
            _ => None,
        };
        if let Some(result) = result {
            let Some(job) = self.projects.git_job.take() else {
                return;
            };
            let project_id = job.project_id;
            if let Some(handle) = job.handle {
                let _ = handle.join();
            }
            match result {
                Ok(inspection) => {
                    self.projects.git = Some(ProjectGitState {
                        project_id,
                        loading: false,
                        inspection: Some(inspection),
                        error: None,
                    });
                }
                Err(error) => {
                    self.projects.git = Some(ProjectGitState {
                        project_id,
                        loading: false,
                        inspection: None,
                        error: Some(error),
                    });
                }
            }
        } else if self.projects.git_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }

    pub(crate) fn close_other_modals(&mut self) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.event_editor = None;
        self.project_editor = None;
        self.project_milestone_editor = None;
        self.session_editor = None;
        self.ingredient_editor = None;
        self.recipe_editor = None;
        self.supplement_editor = None;
        self.meal_slot_editor = None;
        self.inventory_editor = None;
        self.maintenance_editor = None;
        self.saved_view_editor = None;
        self.routine_editor = None;
        self.confirm = None;
    }
}

fn format_duration(duration: chrono::Duration) -> String {
    let seconds = duration.num_seconds().max(0);
    let hours = seconds / 3600;
    let minutes = (seconds % 3600) / 60;
    if hours > 0 {
        format!("{hours}h {minutes:02}m")
    } else {
        format!("{minutes}m")
    }
}
