//! Local-first SQLite storage for Personal Command Center.
//!
//! This crate owns schema migrations, pragmas, repository implementations and
//! database backups. Domain crates never construct SQL directly.

#![forbid(unsafe_code)]

mod database;
mod migrations;
mod sqlite_calendar_repository;
mod sqlite_goal_repository;
mod sqlite_inventory_repository;
mod sqlite_journal_repository;
mod sqlite_kitchen_repository;
mod sqlite_project_repository;
mod sqlite_reminder_repository;
mod sqlite_task_repository;
mod sqlite_wellness_repository;
mod time;

pub use database::{Database, IntegrityReport};
pub use migrations::{MIGRATIONS, Migration, latest_version};
pub use sqlite_calendar_repository::SqliteCalendarRepository;
pub use sqlite_goal_repository::SqliteGoalRepository;
pub use sqlite_inventory_repository::SqliteInventoryRepository;
pub use sqlite_journal_repository::SqliteJournalRepository;
pub use sqlite_kitchen_repository::SqliteKitchenRepository;
pub use sqlite_project_repository::SqliteProjectRepository;
pub use sqlite_reminder_repository::SqliteReminderRepository;
pub use sqlite_task_repository::SqliteTaskRepository;
pub use sqlite_wellness_repository::SqliteWellnessRepository;
