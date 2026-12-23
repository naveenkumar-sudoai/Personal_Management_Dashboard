//! Saved task views: load, create from current filters, apply and delete.

use pcc_tasks::{SavedTaskView, SavedTaskViewDraft, SavedTaskViewKind};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::saved_view_editor::SavedViewEditorState;
use crate::state::{PlanningMode, PlanningView, ToastKind};

impl PccApp {
    pub(crate) fn ensure_saved_views(&mut self) {
        if self.planning.saved_views_version == Some(self.data_version) {
            return;
        }
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.tasks.saved_views()
        };
        match result {
            Ok(views) => {
                self.planning.saved_views = views;
                self.planning.saved_views_version = Some(self.data_version);
            }
            Err(error) => {
                self.planning.saved_views_version = Some(self.data_version);
                self.toast(
                    ToastKind::Error,
                    format!("Could not load saved views: {error}"),
                );
            }
        }
    }

    pub(crate) fn open_saved_view_editor(&mut self) {
        self.close_other_modals();
        self.saved_view_editor = Some(SavedViewEditorState::new());
    }

    pub(crate) fn save_saved_view_from_editor(&mut self, name: String) {
        let (kind, list_id) = match self.planning.view {
            PlanningView::AllOpen => (SavedTaskViewKind::AllOpen, None),
            PlanningView::Today => (SavedTaskViewKind::Today, None),
            PlanningView::ThisWeek => (SavedTaskViewKind::ThisWeek, None),
            PlanningView::Upcoming => (SavedTaskViewKind::Upcoming, None),
            PlanningView::Overdue => (SavedTaskViewKind::Overdue, None),
            PlanningView::Completed => (SavedTaskViewKind::Completed, None),
            PlanningView::List(id) => (SavedTaskViewKind::List, Some(id)),
        };
        let draft = SavedTaskViewDraft {
            name,
            kind,
            list_id,
            search: self.planning.search.clone(),
            category_id: self.planning.category_filter,
            priority: self.planning.priority_filter,
            tag: self.planning.tag_filter.clone(),
        };
        let result = {
            let Ok(workspace) = &self.workspace else {
                if let Some(editor) = self.saved_view_editor.as_mut() {
                    editor.error = Some("The database is unavailable.".to_owned());
                }
                return;
            };
            workspace
                .tasks
                .create_saved_view(draft, crate::state::now_utc())
        };
        match result {
            Ok(_) => {
                self.saved_view_editor = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Saved view added.");
            }
            Err(error) => {
                if let Some(editor) = self.saved_view_editor.as_mut() {
                    editor.error = Some(error.to_string());
                } else {
                    self.toast(ToastKind::Error, error.to_string());
                }
            }
        }
    }

    pub(crate) fn apply_saved_view(&mut self, view: &SavedTaskView) {
        self.planning.mode = PlanningMode::Tasks;
        self.planning.view = match view.kind {
            SavedTaskViewKind::AllOpen => PlanningView::AllOpen,
            SavedTaskViewKind::Today => PlanningView::Today,
            SavedTaskViewKind::ThisWeek => PlanningView::ThisWeek,
            SavedTaskViewKind::Upcoming => PlanningView::Upcoming,
            SavedTaskViewKind::Overdue => PlanningView::Overdue,
            SavedTaskViewKind::Completed => PlanningView::Completed,
            SavedTaskViewKind::List => view
                .list_id
                .filter(|id| self.summary.lists.iter().any(|list| list.id == *id))
                .map(PlanningView::List)
                .unwrap_or(PlanningView::AllOpen),
        };
        self.planning.search = view.search.clone();
        self.planning.category_filter = view.category_id;
        self.planning.priority_filter = view.priority;
        self.planning.tag_filter = view.tag.clone();
        self.planning.loaded_key = None;
    }

    pub(crate) fn ask_delete_saved_view(&mut self, view: &SavedTaskView) {
        self.close_other_modals();
        self.confirm = Some(ConfirmDialog::delete_saved_view(view));
    }

    pub(crate) fn delete_saved_view(&mut self, id: pcc_tasks::SavedTaskViewId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.tasks.delete_saved_view(id)
        };
        match result {
            Ok(()) => {
                self.confirm = None;
                self.invalidate_data();
                self.toast(ToastKind::Success, "Saved view deleted.");
            }
            Err(error) => {
                if let Some(confirm) = self.confirm.as_mut() {
                    confirm.error = Some(error.to_string());
                }
            }
        }
    }
}
