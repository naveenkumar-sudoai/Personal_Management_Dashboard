//! Storage interface for the task module.
//!
//! The storage crate implements this trait; tests and future alternative stores
//! (for example a mobile-friendly adapter) can implement it without depending on
//! SQLite.

use chrono::NaiveDate;
use pcc_core::Result;

use crate::ids::{SavedTaskViewId, TaskCategoryId, TaskId, TaskListId};
use crate::models::{Task, TaskCategory, TaskCounts, TaskFilter, TaskList};
use crate::saved_views::SavedTaskView;

/// Persistence operations required by the task service.
///
/// Implementations must apply each save atomically, including tags and
/// subtasks. `save_completion` must commit the completed task and an optional
/// successor in one transaction so that recurring tasks can never be duplicated
/// or left half-applied.
pub trait TaskRepository: Send + Sync {
    /// All lists in creation order.
    fn lists(&self) -> Result<Vec<TaskList>>;

    /// Look up one list.
    fn list(&self, id: TaskListId) -> Result<Option<TaskList>>;

    /// Insert or update a list.
    fn save_list(&self, list: &TaskList) -> Result<()>;

    /// Delete a list. The default list and non-empty lists must be protected.
    fn delete_list(&self, id: TaskListId) -> Result<()>;

    /// All categories in name order.
    fn categories(&self) -> Result<Vec<TaskCategory>>;

    /// Insert or update a category.
    fn save_category(&self, category: &TaskCategory) -> Result<()>;

    /// Delete a category. Tasks in that category become uncategorised.
    fn delete_category(&self, id: TaskCategoryId) -> Result<()>;

    /// Tags currently attached to at least one task.
    fn tags(&self) -> Result<Vec<String>>;
    /// All shared tags, including journal-only tags.
    fn all_tags(&self) -> Result<Vec<String>>;
    /// Rename a shared tag, merging into an existing tag when necessary.
    fn rename_tag(&self, old: &str, new: &str) -> Result<()>;
    /// Delete a shared tag and its task/journal links.
    fn delete_tag(&self, name: &str) -> Result<()>;

    /// Query tasks using the given filter and local reference date.
    fn tasks(&self, filter: &TaskFilter, reference_date: NaiveDate) -> Result<Vec<Task>>;

    /// Look up one complete task aggregate.
    fn task(&self, id: TaskId) -> Result<Option<Task>>;

    /// Insert or update a task with tags and subtasks in one transaction.
    fn save_task(&self, task: &Task) -> Result<()>;

    /// Atomically save a task completion transition and its optional recurrence
    /// successor.
    fn save_completion(&self, task: &Task, successor: Option<&Task>) -> Result<()>;

    /// Delete a task and its subtasks.
    fn delete_task(&self, id: TaskId) -> Result<()>;

    /// Aggregate task counters.
    fn counts(&self, reference_date: NaiveDate) -> Result<TaskCounts>;

    /// Find the instance generated from a given recurring task, if any.
    fn find_recurrence_successor(&self, source_id: TaskId) -> Result<Option<Task>>;

    /// All saved task views.
    fn saved_views(&self) -> Result<Vec<SavedTaskView>>;
    /// Insert or update a saved task view.
    fn save_saved_view(&self, view: &SavedTaskView) -> Result<()>;
    /// Delete a saved task view.
    fn delete_saved_view(&self, id: SavedTaskViewId) -> Result<()>;
}
