//! Task module domain and application service.
//!
//! This crate contains no UI and no SQLite code. That keeps business rules
//! reusable from future mobile clients and from a future AI tool layer.

#![forbid(unsafe_code)]

mod dates;
mod ids;
mod models;
mod repository;
mod saved_views;
mod service;

pub use dates::{calendar_week_bounds, next_due_date};
pub use ids::{SavedTaskViewId, SubtaskId, TaskCategoryId, TaskId, TaskListId};
pub use models::{
    CompleteTaskOutcome, DueFilter, MAX_LIST_NAME_CHARS, MAX_SUBTASKS_PER_TASK, MAX_TAG_CHARS,
    MAX_TAGS_PER_TASK, MAX_TASK_NOTES_CHARS, MAX_TASK_TITLE_CHARS, Subtask, SubtaskDraft, Task,
    TaskCategory, TaskCounts, TaskDraft, TaskFilter, TaskList, TaskPriority, TaskRecurrence,
    TaskStatusFilter,
};
pub use repository::TaskRepository;
pub use saved_views::{SavedTaskView, SavedTaskViewDraft, SavedTaskViewKind};
pub use service::TaskService;
