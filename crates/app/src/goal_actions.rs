//! Goal and milestone mutations requested by the UI.

use pcc_core::PLANNING_MODULE;
use pcc_life::{Goal, GoalDraft, GoalId, GoalStatus, Milestone, MilestoneDraft, MilestoneId};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::goal_editor::{GoalEditorState, MilestoneEditorState};
use crate::sound::SoundEffect;
use crate::state::{PlanningMode, ToastKind, now_utc};

impl PccApp {
    /// Navigate to the Goals tab of Planning.
    pub(crate) fn go_to_goals(&mut self) {
        self.planning.mode = PlanningMode::Goals;
        self.planning.loaded_key = None;
        self.navigate_to(PLANNING_MODULE);
    }

    pub(crate) fn open_new_goal(&mut self) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.milestone_editor = None;
        self.confirm = None;
        self.goal_editor = Some(GoalEditorState::new());
    }

    pub(crate) fn open_goal_editor(&mut self, goal: &Goal) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.milestone_editor = None;
        self.confirm = None;
        self.goal_editor = Some(GoalEditorState::from_goal(goal));
    }

    pub(crate) fn save_goal_from_editor(&mut self, draft: GoalDraft) {
        let goal_id = self.goal_editor.as_ref().and_then(|editor| editor.goal_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.goal_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match goal_id {
                Some(id) => workspace
                    .goals
                    .update_goal(id, draft, now_utc())
                    .map(|_| "Goal updated."),
                None => workspace
                    .goals
                    .create_goal(draft, now_utc())
                    .map(|_| "Goal created."),
            }
        };
        match result {
            Ok(message) => {
                self.goal_editor = None;
                self.invalidate_data();
                self.play_sound(SoundEffect::Success);
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.goal_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn set_goal_status(&mut self, id: GoalId, status: GoalStatus) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.goals.set_status(id, status, now_utc())
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                if status == GoalStatus::Completed {
                    self.play_sound(SoundEffect::TaskComplete);
                } else {
                    self.play_sound(SoundEffect::Success);
                }
                self.toast(
                    ToastKind::Success,
                    match status {
                        GoalStatus::Active => "Goal reopened.",
                        GoalStatus::Completed => "Goal completed.",
                        GoalStatus::Archived => "Goal archived.",
                    },
                );
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn ask_delete_goal(&mut self, goal: &Goal) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.confirm = Some(ConfirmDialog::delete_goal(goal));
    }

    pub(crate) fn delete_goal(&mut self, id: GoalId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.goals.delete_goal(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.milestone_editor = None;
                self.invalidate_data();
                self.toast(
                    ToastKind::Success,
                    "Goal deleted. Its linked tasks were kept.",
                );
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

    pub(crate) fn open_new_milestone(&mut self, goal_id: GoalId) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.confirm = None;
        self.milestone_editor = Some(MilestoneEditorState::new(goal_id));
    }

    pub(crate) fn open_milestone_editor(&mut self, milestone: &Milestone) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.confirm = None;
        self.milestone_editor = Some(MilestoneEditorState::from_milestone(milestone));
    }

    pub(crate) fn save_milestone_from_editor(&mut self, draft: MilestoneDraft) {
        let editor = self
            .milestone_editor
            .as_ref()
            .map(|editor| (editor.goal_id, editor.milestone_id));
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.milestone_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match editor {
                Some((_, Some(id))) => workspace
                    .goals
                    .update_milestone(id, draft, now_utc())
                    .map(|_| "Milestone updated."),
                Some((goal_id, None)) => workspace
                    .goals
                    .add_milestone(goal_id, draft, now_utc())
                    .map(|_| "Milestone added."),
                None => return,
            }
        };
        match result {
            Ok(message) => {
                self.milestone_editor = None;
                self.invalidate_data();
                self.play_sound(SoundEffect::Success);
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.milestone_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn set_milestone_completed(&mut self, id: MilestoneId, completed: bool) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .goals
                .set_milestone_completed(id, completed, now_utc())
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn ask_delete_milestone(&mut self, milestone: &Milestone) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.confirm = Some(ConfirmDialog::delete_milestone(milestone));
    }

    pub(crate) fn delete_milestone(&mut self, id: MilestoneId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.goals.delete_milestone(id)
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
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }
}
