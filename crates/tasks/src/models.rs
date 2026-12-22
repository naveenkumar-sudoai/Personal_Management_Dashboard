//! Task-domain entities, values and drafts.
//!
//! These types are independent of SQLite and egui. Storage and UI crates map
//! them at their boundaries.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{SubtaskId, TaskCategoryId, TaskId, TaskListId};

/// Default title limit. Generous enough for normal tasks, small enough to keep
/// lists readable.
pub const MAX_TASK_TITLE_CHARS: usize = 300;
/// Maximum length of task notes.
pub const MAX_TASK_NOTES_CHARS: usize = 50_000;
/// Maximum number of tags attached to one task.
pub const MAX_TAGS_PER_TASK: usize = 24;
/// Maximum length of one tag.
pub const MAX_TAG_CHARS: usize = 40;
/// Maximum number of subtasks on one task.
pub const MAX_SUBTASKS_PER_TASK: usize = 50;
/// Maximum length of a list or category name.
pub const MAX_LIST_NAME_CHARS: usize = 60;

/// Task priority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPriority {
    /// Low priority.
    Low,
    /// Normal priority (default).
    #[default]
    Medium,
    /// High priority.
    High,
    /// Urgent and attention-grabbing.
    Urgent,
}

impl TaskPriority {
    /// All priorities in display order.
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Urgent];

    /// Label used in UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Urgent => "Urgent",
        }
    }

    /// Stable database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Urgent => "urgent",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "urgent" => Some(Self::Urgent),
            _ => None,
        }
    }
}

/// Recurrence interval for a task.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskRecurrence {
    /// Does not repeat.
    #[default]
    None,
    /// Repeats every day.
    Daily,
    /// Repeats every seven days.
    Weekly,
    /// Repeats every calendar month.
    Monthly,
}

impl TaskRecurrence {
    /// All recurrence choices in display order.
    pub const ALL: [Self; 4] = [Self::None, Self::Daily, Self::Weekly, Self::Monthly];

    /// Label used in UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Does not repeat",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
        }
    }

    /// Stable database representation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            "monthly" => Some(Self::Monthly),
            _ => None,
        }
    }

    /// Whether this task repeats.
    pub fn is_recurring(self) -> bool {
        self != Self::None
    }
}

/// A user-created task list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskList {
    /// Identifier.
    pub id: TaskListId,
    /// Unique display name (case-insensitive in storage).
    pub name: String,
    /// Hex accent color, for example `#2DD4BF`.
    pub color: String,
    /// True for the built-in default "Inbox" list. It cannot be deleted.
    pub is_default: bool,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// A user-created task category.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskCategory {
    /// Identifier.
    pub id: TaskCategoryId,
    /// Unique display name (case-insensitive in storage).
    pub name: String,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
}

/// A subtask belonging to a task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subtask {
    /// Identifier.
    pub id: SubtaskId,
    /// Parent task.
    pub task_id: TaskId,
    /// Subtask title.
    pub title: String,
    /// Completion state.
    pub completed: bool,
    /// Stable display order.
    pub position: i64,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// A complete task aggregate, including tags and subtasks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    /// Identifier.
    pub id: TaskId,
    /// Required title.
    pub title: String,
    /// Optional plain-text notes.
    pub notes: String,
    /// Owning list.
    pub list_id: TaskListId,
    /// Optional category.
    pub category_id: Option<TaskCategoryId>,
    /// Priority level.
    pub priority: TaskPriority,
    /// Optional due date in the user's local calendar. Stored as a date only.
    pub due_date: Option<NaiveDate>,
    /// Recurrence interval. Repeating tasks always have a due date.
    pub recurrence: TaskRecurrence,
    /// If this instance was generated by completing a recurring task, the
    /// instance that generated it. Used to prevent duplicate successors.
    pub recurrence_source_id: Option<TaskId>,
    /// Completion timestamp in UTC, or `None` while open.
    pub completed_at: Option<DateTime<Utc>>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
    /// Tags, case-insensitively unique and sorted for display.
    pub tags: Vec<String>,
    /// Subtasks in display order.
    pub subtasks: Vec<Subtask>,
}

impl Task {
    /// Whether this task is complete.
    pub fn is_completed(&self) -> bool {
        self.completed_at.is_some()
    }

    /// Number of completed subtasks.
    pub fn completed_subtask_count(&self) -> usize {
        self.subtasks
            .iter()
            .filter(|subtask| subtask.completed)
            .count()
    }
}

/// A subtask supplied by the UI when creating or editing a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtaskDraft {
    /// Existing id, or `None` for a new subtask.
    pub id: Option<SubtaskId>,
    /// Subtask title.
    pub title: String,
    /// Completion state.
    pub completed: bool,
}

/// Mutable task fields supplied by the UI for a create or update operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskDraft {
    /// Title.
    pub title: String,
    /// Notes.
    pub notes: String,
    /// Owning list. Required: every task belongs to a list.
    pub list_id: TaskListId,
    /// Optional category.
    pub category_id: Option<TaskCategoryId>,
    /// Priority.
    pub priority: TaskPriority,
    /// Optional due date.
    pub due_date: Option<NaiveDate>,
    /// Recurrence.
    pub recurrence: TaskRecurrence,
    /// Raw tags supplied by the UI. The service trims and deduplicates them.
    pub tags: Vec<String>,
    /// Raw subtasks supplied by the UI.
    pub subtasks: Vec<SubtaskDraft>,
}

impl TaskDraft {
    /// Start a new draft in a given list with sensible defaults.
    pub fn new(list_id: TaskListId) -> Self {
        Self {
            title: String::new(),
            notes: String::new(),
            list_id,
            category_id: None,
            priority: TaskPriority::Medium,
            due_date: None,
            recurrence: TaskRecurrence::None,
            tags: Vec::new(),
            subtasks: Vec::new(),
        }
    }

    /// Start a new draft with a title already filled in.
    pub fn new_with_title(list_id: TaskListId, title: impl Into<String>) -> Self {
        let mut draft = Self::new(list_id);
        draft.title = title.into();
        draft
    }

    /// Create a draft from an existing task.
    pub fn from_task(task: &Task) -> Self {
        Self {
            title: task.title.clone(),
            notes: task.notes.clone(),
            list_id: task.list_id,
            category_id: task.category_id,
            priority: task.priority,
            due_date: task.due_date,
            recurrence: task.recurrence,
            tags: task.tags.clone(),
            subtasks: task
                .subtasks
                .iter()
                .map(|subtask| SubtaskDraft {
                    id: Some(subtask.id),
                    title: subtask.title.clone(),
                    completed: subtask.completed,
                })
                .collect(),
        }
    }
}

/// Aggregate counters shown in navigation and on Home.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TaskCounts {
    /// All open tasks.
    pub open: u32,
    /// Open tasks due exactly today.
    pub due_today: u32,
    /// Open tasks due in the current Monday-to-Sunday calendar week.
    pub due_this_week: u32,
    /// Open tasks due before today.
    pub overdue: u32,
    /// All completed tasks in history.
    pub completed: u32,
}

/// Result of attempting to complete a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteTaskOutcome {
    /// The updated task.
    pub task: Task,
    /// The next repeating instance, if one exists or was created.
    pub next_task: Option<Task>,
}

/// A status change, used when updating a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskStatusFilter {
    /// Open tasks only (default).
    Open,
    /// Completed tasks only.
    Completed,
    /// Both open and completed.
    All,
}

/// Due-date filtering modes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DueFilter {
    /// No due-date restriction (default).
    #[default]
    Any,
    /// Due exactly today.
    Today,
    /// Due in the current Monday-to-Sunday calendar week.
    ThisWeek,
    /// Due after today.
    Upcoming,
    /// Due before today.
    Overdue,
    /// Tasks with no due date.
    NoDue,
}

/// Query used to filter tasks. The repository applies it in SQL; the UI maps
/// daily, weekly and custom-list views onto this single structure.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TaskFilter {
    /// Completion status.
    pub status: TaskStatusFilter,
    /// Due-date window.
    pub due: DueFilter,
    /// Restrict to a list.
    pub list_id: Option<TaskListId>,
    /// Restrict to a category.
    pub category_id: Option<TaskCategoryId>,
    /// Restrict to a priority.
    pub priority: Option<TaskPriority>,
    /// Restrict to tasks carrying this tag (case-insensitive).
    pub tag: Option<String>,
    /// Case-insensitive substring search over title and notes.
    pub search: Option<String>,
    /// Optional result cap.
    pub limit: Option<u32>,
}

impl Default for TaskStatusFilter {
    fn default() -> Self {
        Self::Open
    }
}
