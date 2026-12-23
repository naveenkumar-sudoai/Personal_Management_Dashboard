//! Wellness routine loading, completion marks, history and CRUD.

use pcc_life::{Routine, RoutineDraft, RoutineId, WellnessFilter};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::routine_editor::RoutineEditorState;
use crate::sound::SoundEffect;
use crate::state::{ToastKind, now_utc};

impl PccApp {
    pub(crate) fn ensure_wellness(&mut self) {
        if self.wellness.loaded_version != Some(self.data_version) {
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                workspace.wellness.routines(&WellnessFilter {
                    search: String::new(),
                    include_archived: true,
                })
            };
            match result {
                Ok(routines) => {
                    self.wellness.routines = routines;
                    self.wellness.loaded_version = Some(self.data_version);
                }
                Err(error) => self.toast(
                    ToastKind::Error,
                    format!("Could not load wellness routines: {error}"),
                ),
            }
        }
        if let Some(selected) = self.wellness.selected_id
            && !self
                .wellness
                .routines
                .iter()
                .any(|routine| routine.id == selected)
        {
            self.wellness.selected_id = None;
            self.wellness.detail_key = None;
        }
        if self.wellness.selected_id.is_none() {
            self.wellness.selected_id = self
                .wellness
                .routines
                .iter()
                .find(|routine| !routine.archived)
                .or_else(|| self.wellness.routines.first())
                .map(|routine| routine.id);
            self.wellness.detail_key = None;
        }

        let today_logs = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.wellness.logs_on(self.current_date)
        };
        match today_logs {
            Ok(logs) => self.wellness.today_logs = logs,
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not load today's wellness marks: {error}"),
            ),
        }

        let recent_logs = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            let mut logs = Vec::new();
            for offset in 0..7 {
                let date = self.current_date - chrono::Duration::days(offset);
                match workspace.wellness.logs_on(date) {
                    Ok(mut day_logs) => logs.append(&mut day_logs),
                    Err(error) => {
                        self.toast(
                            ToastKind::Error,
                            format!("Could not load wellness history: {error}"),
                        );
                        logs.clear();
                        break;
                    }
                }
            }
            logs
        };
        self.wellness.recent_logs = recent_logs;

        let Some(selected) = self.wellness.selected_id else {
            self.wellness.selected_logs.clear();
            self.wellness.detail_key = None;
            return;
        };
        if self.wellness.detail_key == Some((selected, self.data_version)) {
            return;
        }
        let logs = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.wellness.logs(selected)
        };
        match logs {
            Ok(logs) => {
                self.wellness.selected_logs = logs;
                self.wellness.detail_key = Some((selected, self.data_version));
            }
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not load routine history: {error}"),
            ),
        }
    }

    pub(crate) fn select_routine(&mut self, routine_id: RoutineId) {
        if self.wellness.selected_id != Some(routine_id) {
            self.wellness.selected_id = Some(routine_id);
            self.wellness.detail_key = None;
        }
    }

    pub(crate) fn open_new_routine(&mut self) {
        self.close_other_modals();
        self.routine_editor = Some(RoutineEditorState::new());
    }

    pub(crate) fn open_routine_editor(&mut self, routine: &Routine) {
        self.close_other_modals();
        self.routine_editor = Some(RoutineEditorState::from_routine(routine));
    }

    pub(crate) fn save_routine_from_editor(&mut self, draft: RoutineDraft) {
        let routine_id = self
            .routine_editor
            .as_ref()
            .and_then(|editor| editor.routine_id);
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.routine_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            match routine_id {
                Some(id) => workspace
                    .wellness
                    .update_routine(id, draft, now_utc())
                    .map(|_| "Routine updated."),
                None => workspace
                    .wellness
                    .create_routine(draft, now_utc())
                    .map(|_| "Routine added."),
            }
        };
        match result {
            Ok(message) => {
                self.routine_editor = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, message);
            }
            Err(error) => {
                if let Some(editor) = self.routine_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn ask_delete_routine(&mut self, routine: &Routine) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_routine(routine));
    }

    pub(crate) fn delete_routine(&mut self, id: RoutineId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.wellness.delete_routine(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                if self.wellness.selected_id == Some(id) {
                    self.wellness.selected_id = None;
                }
                self.invalidate_data();
                self.toast(ToastKind::Success, "Routine deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }

    pub(crate) fn set_routine_archived(&mut self, id: RoutineId, archived: bool) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.wellness.set_archived(id, archived, now_utc())
        };
        match result {
            Ok(_) => {
                self.invalidate_data();
                self.toast(
                    ToastKind::Success,
                    if archived {
                        "Routine archived."
                    } else {
                        "Routine restored."
                    },
                );
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }

    pub(crate) fn set_routine_completed_today(&mut self, id: RoutineId, completed: bool) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace
                .wellness
                .set_completed(id, self.current_date, completed, "", now_utc())
        };
        match result {
            Ok(()) => {
                self.invalidate_data();
                if completed {
                    self.play_sound(SoundEffect::Success);
                    self.toast(ToastKind::Success, "Routine marked complete.");
                }
            }
            Err(error) => self.toast(ToastKind::Error, error.to_string()),
        }
    }
}
