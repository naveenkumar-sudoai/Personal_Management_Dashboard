//! Saved task-view definitions.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::ids::{SavedTaskViewId, TaskCategoryId, TaskListId};
use crate::models::{DueFilter, TaskFilter, TaskPriority, TaskStatusFilter};

/// Base task view that a saved view starts from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SavedTaskViewKind {
    /// All open tasks.
    #[default]
    AllOpen,
    /// Open tasks due today.
    Today,
    /// Open tasks due this week.
    ThisWeek,
    /// Open tasks due after today.
    Upcoming,
    /// Open tasks that are overdue.
    Overdue,
    /// Completed tasks.
    Completed,
    /// Open tasks in a specific list.
    List,
}

impl SavedTaskViewKind {
    /// Stable database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AllOpen => "all_open",
            Self::Today => "today",
            Self::ThisWeek => "this_week",
            Self::Upcoming => "upcoming",
            Self::Overdue => "overdue",
            Self::Completed => "completed",
            Self::List => "list",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "all_open" => Some(Self::AllOpen),
            "today" => Some(Self::Today),
            "this_week" => Some(Self::ThisWeek),
            "upcoming" => Some(Self::Upcoming),
            "overdue" => Some(Self::Overdue),
            "completed" => Some(Self::Completed),
            "list" => Some(Self::List),
            _ => None,
        }
    }
}

/// A named task view with optional custom filters.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTaskView {
    /// Identifier.
    pub id: SavedTaskViewId,
    /// Display name.
    pub name: String,
    /// Base view.
    pub kind: SavedTaskViewKind,
    /// List required for the list view.
    pub list_id: Option<TaskListId>,
    /// Search query.
    pub search: String,
    /// Category filter.
    pub category_id: Option<TaskCategoryId>,
    /// Priority filter.
    pub priority: Option<TaskPriority>,
    /// Tag filter (case-insensitive).
    pub tag: Option<String>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

impl SavedTaskView {
    /// The effective task filter for this saved view.
    pub fn filter(&self) -> TaskFilter {
        let (status, due) = match self.kind {
            SavedTaskViewKind::Today => (TaskStatusFilter::Open, DueFilter::Today),
            SavedTaskViewKind::ThisWeek => (TaskStatusFilter::Open, DueFilter::ThisWeek),
            SavedTaskViewKind::Upcoming => (TaskStatusFilter::Open, DueFilter::Upcoming),
            SavedTaskViewKind::Overdue => (TaskStatusFilter::Open, DueFilter::Overdue),
            SavedTaskViewKind::Completed => (TaskStatusFilter::Completed, DueFilter::Any),
            SavedTaskViewKind::AllOpen | SavedTaskViewKind::List => {
                (TaskStatusFilter::Open, DueFilter::Any)
            }
        };
        TaskFilter {
            status,
            due,
            list_id: (self.kind == SavedTaskViewKind::List)
                .then_some(self.list_id)
                .flatten(),
            category_id: self.category_id,
            priority: self.priority,
            tag: self.tag.clone(),
            search: Some(self.search.clone()),
            limit: None,
        }
    }
}

/// User-entered saved view fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedTaskViewDraft {
    /// Display name.
    pub name: String,
    /// Base view.
    pub kind: SavedTaskViewKind,
    /// List id for the list view.
    pub list_id: Option<TaskListId>,
    /// Search query.
    pub search: String,
    /// Category filter.
    pub category_id: Option<TaskCategoryId>,
    /// Priority filter.
    pub priority: Option<TaskPriority>,
    /// Tag filter.
    pub tag: Option<String>,
}
