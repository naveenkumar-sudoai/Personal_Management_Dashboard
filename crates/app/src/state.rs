//! Application state shared by the shell and feature views.

use std::sync::mpsc::Receiver;
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime};

use chrono::{NaiveDate, Utc};
use pcc_core::{AppPaths, PccError, Result};
use pcc_storage::{Database, SqliteTaskRepository};
use pcc_tasks::{
    DueFilter, Task, TaskCategory, TaskCategoryId, TaskCounts, TaskFilter, TaskList, TaskListId,
    TaskPriority, TaskService, TaskStatusFilter,
};

/// Runtime services available once the database has opened successfully.
#[derive(Clone)]
pub(crate) struct Workspace {
    pub(crate) database: Database,
    pub(crate) tasks: TaskService<SqliteTaskRepository>,
}

impl Workspace {
    /// Open the application-owned database and build services.
    pub(crate) fn open(paths: &AppPaths) -> Result<Self> {
        paths.ensure_directories()?;
        let database = Database::open(paths.database_file())?;
        let repository = SqliteTaskRepository::new(database.clone());
        Ok(Self {
            database,
            tasks: TaskService::new(repository),
        })
    }
}

/// Cached summary data shared by Home, Planning navigation, and quick capture.
#[derive(Clone, Default)]
pub(crate) struct TaskSummary {
    pub(crate) lists: Vec<TaskList>,
    pub(crate) categories: Vec<TaskCategory>,
    pub(crate) tags: Vec<String>,
    pub(crate) counts: TaskCounts,
    pub(crate) today_tasks: Vec<Task>,
    pub(crate) upcoming_tasks: Vec<Task>,
    pub(crate) default_list_id: Option<TaskListId>,
}

impl TaskSummary {
    /// Load the current summary from the task service.
    pub(crate) fn load(
        tasks: &TaskService<SqliteTaskRepository>,
        today: NaiveDate,
    ) -> Result<Self> {
        let lists = tasks.lists()?;
        let default_list_id = lists
            .iter()
            .find(|list| list.is_default)
            .map(|list| list.id);
        let categories = tasks.categories()?;
        let tags = tasks.tags()?;
        let counts = tasks.counts(today)?;
        let today_tasks = tasks.tasks(
            &TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Today,
                limit: Some(6),
                ..TaskFilter::default()
            },
            today,
        )?;
        let upcoming_tasks = tasks.tasks(
            &TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Upcoming,
                limit: Some(5),
                ..TaskFilter::default()
            },
            today,
        )?;
        Ok(Self {
            lists,
            categories,
            tags,
            counts,
            today_tasks,
            upcoming_tasks,
            default_list_id,
        })
    }
}

/// Which task view is selected in Planning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlanningView {
    AllOpen,
    Today,
    ThisWeek,
    Upcoming,
    Overdue,
    Completed,
    List(TaskListId),
}

impl PlanningView {
    /// Base status and due filters for this view.
    pub(crate) fn base_filter(&self) -> TaskFilter {
        match self {
            Self::AllOpen => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Any,
                ..TaskFilter::default()
            },
            Self::Today => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Today,
                ..TaskFilter::default()
            },
            Self::ThisWeek => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::ThisWeek,
                ..TaskFilter::default()
            },
            Self::Upcoming => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Upcoming,
                ..TaskFilter::default()
            },
            Self::Overdue => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Overdue,
                ..TaskFilter::default()
            },
            Self::Completed => TaskFilter {
                status: TaskStatusFilter::Completed,
                due: DueFilter::Any,
                ..TaskFilter::default()
            },
            Self::List(list_id) => TaskFilter {
                status: TaskStatusFilter::Open,
                list_id: Some(*list_id),
                ..TaskFilter::default()
            },
        }
    }

    /// Human-readable label, resolving custom list names.
    pub(crate) fn label(&self, lists: &[TaskList]) -> String {
        match self {
            Self::AllOpen => "All open".to_owned(),
            Self::Today => "Today".to_owned(),
            Self::ThisWeek => "This week".to_owned(),
            Self::Upcoming => "Upcoming".to_owned(),
            Self::Overdue => "Overdue".to_owned(),
            Self::Completed => "Completed".to_owned(),
            Self::List(id) => lists
                .iter()
                .find(|list| list.id == *id)
                .map(|list| list.name.clone())
                .unwrap_or_else(|| "List".to_owned()),
        }
    }

    /// Optional count shown in the view switcher.
    pub(crate) fn count(&self, counts: &TaskCounts) -> Option<u32> {
        match self {
            Self::AllOpen => Some(counts.open),
            Self::Today => Some(counts.due_today),
            Self::ThisWeek => Some(counts.due_this_week),
            Self::Overdue => Some(counts.overdue),
            Self::Completed => Some(counts.completed),
            Self::Upcoming | Self::List(_) => None,
        }
    }
}

/// Filter state for the task view.
#[derive(Clone, Debug)]
pub(crate) struct PlanningState {
    pub(crate) view: PlanningView,
    pub(crate) search: String,
    pub(crate) category_filter: Option<TaskCategoryId>,
    pub(crate) priority_filter: Option<TaskPriority>,
    pub(crate) tag_filter: Option<String>,
    pub(crate) tasks: Vec<Task>,
    pub(crate) loaded_key: Option<PlanningLoadedKey>,
}

impl Default for PlanningState {
    fn default() -> Self {
        Self {
            view: PlanningView::AllOpen,
            search: String::new(),
            category_filter: None,
            priority_filter: None,
            tag_filter: None,
            tasks: Vec::new(),
            loaded_key: None,
        }
    }
}

impl PlanningState {
    /// Build the effective query from the current view and optional filters.
    pub(crate) fn effective_filter(&self) -> TaskFilter {
        let mut filter = self.view.base_filter();
        filter.search = Some(self.search.clone());
        filter.category_id = self.category_filter;
        filter.priority = self.priority_filter;
        filter.tag = self.tag_filter.clone();
        filter
    }

    /// Whether any optional filter is active.
    pub(crate) fn has_optional_filters(&self) -> bool {
        self.category_filter.is_some()
            || self.priority_filter.is_some()
            || self.tag_filter.is_some()
            || !self.search.trim().is_empty()
    }

    /// Clear search and optional filters, but keep the selected view.
    pub(crate) fn clear_optional_filters(&mut self) {
        self.search.clear();
        self.category_filter = None;
        self.priority_filter = None;
        self.tag_filter = None;
    }

    /// Drop filters that refer to records which no longer exist.
    pub(crate) fn prune_filters(&mut self, summary: &TaskSummary) {
        if let PlanningView::List(id) = self.view
            && !summary.lists.iter().any(|list| list.id == id)
        {
            self.view = PlanningView::AllOpen;
        }
        if let Some(category_id) = self.category_filter
            && !summary
                .categories
                .iter()
                .any(|category| category.id == category_id)
        {
            self.category_filter = None;
        }
        if let Some(tag) = self.tag_filter.clone()
            && !summary
                .tags
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&tag))
        {
            self.tag_filter = None;
        }
    }
}

/// Cache key for the visible task query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanningLoadedKey {
    pub(crate) data_version: u64,
    pub(crate) view: PlanningView,
    pub(crate) search: String,
    pub(crate) category_filter: Option<TaskCategoryId>,
    pub(crate) priority_filter: Option<TaskPriority>,
    pub(crate) tag_filter: Option<String>,
}

impl PlanningState {
    pub(crate) fn key(&self, data_version: u64) -> PlanningLoadedKey {
        PlanningLoadedKey {
            data_version,
            view: self.view.clone(),
            search: self.search.clone(),
            category_filter: self.category_filter,
            priority_filter: self.priority_filter,
            tag_filter: self.tag_filter.clone(),
        }
    }
}

/// A completed backup reported by a background thread.
#[derive(Clone, Debug)]
pub(crate) struct BackupOutcome {
    pub(crate) path: std::path::PathBuf,
}

/// Background backup job. The thread does not own the UI lock.
pub(crate) struct BackupJob {
    pub(crate) receiver: Receiver<std::result::Result<BackupOutcome, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Background integrity-check job.
pub(crate) struct IntegrityJob {
    pub(crate) receiver: Receiver<std::result::Result<pcc_storage::IntegrityReport, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Semantic tone for an operation message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToastKind {
    Success,
    Error,
    Info,
}

/// Transient operation message. Errors remain long enough to read and can be
/// dismissed.
#[derive(Clone, Debug)]
pub(crate) struct Toast {
    pub(crate) kind: ToastKind,
    pub(crate) message: String,
    pub(crate) expires_at: Option<Instant>,
}

/// Information about the most recent backup file.
#[derive(Clone, Debug)]
pub(crate) struct BackupFileInfo {
    pub(crate) path: std::path::PathBuf,
    pub(crate) modified: SystemTime,
    pub(crate) bytes: u64,
}

/// Current date and time helpers. Stored timestamps are UTC; display dates use
/// the machine's local timezone.
pub(crate) fn today_local() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// Current UTC timestamp for record changes.
pub(crate) fn now_utc() -> chrono::DateTime<Utc> {
    Utc::now()
}

/// Convert an internal error to a short user-facing string.
pub(crate) fn error_text(error: PccError) -> String {
    error.to_string()
}
