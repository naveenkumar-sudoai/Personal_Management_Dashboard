//! SQLite implementation of the task repository boundary.

use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_tasks::{
    DueFilter, SavedTaskView, SavedTaskViewId, SavedTaskViewKind, Subtask, Task, TaskCategory,
    TaskCategoryId, TaskCounts, TaskFilter, TaskId, TaskList, TaskListId, TaskPriority,
    TaskRecurrence, TaskRepository, TaskStatusFilter, calendar_week_bounds,
};
use rusqlite::types::{Type, Value};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params, params_from_iter};
use uuid::Uuid;

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const TASK_SELECT: &str = "SELECT id, title, notes, list_id, category_id, priority, due_date, \
                           recurrence, recurrence_source_id, completed_at, created_at, updated_at \
                           FROM tasks";

/// SQLite-backed task repository.
#[derive(Clone, Debug)]
pub struct SqliteTaskRepository {
    database: Database,
}

impl SqliteTaskRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[derive(Debug)]
struct TaskRecord {
    id: String,
    title: String,
    notes: String,
    list_id: String,
    category_id: Option<String>,
    priority: String,
    due_date: Option<String>,
    recurrence: String,
    recurrence_source_id: Option<String>,
    completed_at: Option<String>,
    created_at: String,
    updated_at: String,
}

#[derive(Debug)]
struct SubtaskRecord {
    id: String,
    title: String,
    completed: bool,
    position: i64,
    created_at: String,
    updated_at: String,
}

#[derive(Debug)]
struct ListRecord {
    id: String,
    name: String,
    color: String,
    is_default: bool,
    created_at: String,
    updated_at: String,
}

#[derive(Debug)]
struct CategoryRecord {
    id: String,
    name: String,
    created_at: String,
}

fn task_record(row: &Row<'_>) -> rusqlite::Result<TaskRecord> {
    Ok(TaskRecord {
        id: row.get("id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        list_id: row.get("list_id")?,
        category_id: row.get("category_id")?,
        priority: row.get("priority")?,
        due_date: row.get("due_date")?,
        recurrence: row.get("recurrence")?,
        recurrence_source_id: row.get("recurrence_source_id")?,
        completed_at: row.get("completed_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn subtask_record(row: &Row<'_>) -> rusqlite::Result<SubtaskRecord> {
    Ok(SubtaskRecord {
        id: row.get("id")?,
        title: row.get("title")?,
        completed: row.get("completed")?,
        position: row.get("position")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn list_record(row: &Row<'_>) -> rusqlite::Result<ListRecord> {
    Ok(ListRecord {
        id: row.get("id")?,
        name: row.get("name")?,
        color: row.get("color")?,
        is_default: row.get("is_default")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn category_record(row: &Row<'_>) -> rusqlite::Result<CategoryRecord> {
    Ok(CategoryRecord {
        id: row.get("id")?,
        name: row.get("name")?,
        created_at: row.get("created_at")?,
    })
}

fn db_error(operation: &str, error: rusqlite::Error) -> PccError {
    let message = error.to_string();
    if message.contains("FOREIGN KEY constraint failed") {
        return PccError::validation(
            "The selected task list or category no longer exists. Refresh and try again.",
        );
    }
    PccError::Database(format!("{operation}: {error}"))
}

fn duplicate_task_error(operation: &str, error: rusqlite::Error) -> PccError {
    let message = error.to_string();
    if message.contains("idx_tasks_recurrence_source")
        || message.contains("tasks.recurrence_source_id")
    {
        return PccError::conflict(
            "This task already has a scheduled next occurrence. Reopen the app and refresh before \
             trying again.",
        );
    }
    if message.contains("UNIQUE constraint failed") {
        return PccError::conflict(
            "A duplicate tag, subtask or recurrence reference prevented this task from being saved.",
        );
    }
    db_error(operation, error)
}

fn parse_id<T: FromStr<Err = uuid::Error>>(value: &str, field: &str) -> Result<T> {
    value.parse().map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} identifier stored in the database: {error}"
        ))
    })
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} date stored in the database: {error}"
        ))
    })
}

fn hydrate_task(connection: &Connection, record: TaskRecord) -> Result<Task> {
    let id: TaskId = parse_id(&record.id, "task")?;
    let list_id: TaskListId = parse_id(&record.list_id, "task list")?;
    let category_id = record
        .category_id
        .as_deref()
        .map(|value| parse_id::<TaskCategoryId>(value, "task category"))
        .transpose()?;
    let recurrence_source_id = record
        .recurrence_source_id
        .as_deref()
        .map(|value| parse_id::<TaskId>(value, "recurrence source task"))
        .transpose()?;

    let tags = load_tags(connection, &record.id)?;
    let subtasks = load_subtasks(connection, id, &record.id)?;

    Ok(Task {
        id,
        title: record.title,
        notes: record.notes,
        list_id,
        category_id,
        priority: TaskPriority::from_storage(&record.priority).ok_or_else(|| {
            PccError::Database(format!(
                "Invalid task priority stored in the database: {}",
                record.priority
            ))
        })?,
        due_date: record
            .due_date
            .as_deref()
            .map(|value| parse_date(value, "task due"))
            .transpose()?,
        recurrence: TaskRecurrence::from_storage(&record.recurrence).ok_or_else(|| {
            PccError::Database(format!(
                "Invalid task recurrence stored in the database: {}",
                record.recurrence
            ))
        })?,
        recurrence_source_id,
        completed_at: record
            .completed_at
            .as_deref()
            .map(|value| parse_timestamp(value, "task completion"))
            .transpose()?,
        created_at: parse_timestamp(&record.created_at, "task creation")?,
        updated_at: parse_timestamp(&record.updated_at, "task update")?,
        tags,
        subtasks,
    })
}

fn load_tags(connection: &Connection, task_id: &str) -> Result<Vec<String>> {
    let mut statement = connection
        .prepare(
            "SELECT tags.name
             FROM tags
             INNER JOIN task_tags ON task_tags.tag_id = tags.id
             WHERE task_tags.task_id = ?1
             ORDER BY tags.name COLLATE NOCASE",
        )
        .map_err(|error| db_error("prepare task tag query", error))?;
    let tags = statement
        .query_map([task_id], |row| row.get::<_, String>(0))
        .map_err(|error| db_error("query task tags", error))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| db_error("read task tags", error))?;
    Ok(tags)
}

fn load_subtasks(
    connection: &Connection,
    task_id: TaskId,
    task_id_text: &str,
) -> Result<Vec<Subtask>> {
    let mut statement = connection
        .prepare(
            "SELECT id, title, completed, position, created_at, updated_at
             FROM task_subtasks
             WHERE task_id = ?1
             ORDER BY position ASC, created_at ASC",
        )
        .map_err(|error| db_error("prepare subtask query", error))?;
    let records = statement
        .query_map([task_id_text], subtask_record)
        .map_err(|error| db_error("query subtasks", error))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| db_error("read subtasks", error))?;

    records
        .into_iter()
        .map(|record| {
            Ok(Subtask {
                id: parse_id(&record.id, "subtask")?,
                task_id,
                title: record.title,
                completed: record.completed,
                position: record.position,
                created_at: parse_timestamp(&record.created_at, "subtask creation")?,
                updated_at: parse_timestamp(&record.updated_at, "subtask update")?,
            })
        })
        .collect()
}

fn query_optional_task(
    connection: &Connection,
    sql: &str,
    parameter: &str,
) -> Result<Option<Task>> {
    let record = connection
        .query_row(sql, params![parameter], task_record)
        .optional()
        .map_err(|error| db_error("load task", error))?;
    record
        .map(|record| hydrate_task(connection, record))
        .transpose()
}

fn to_list(record: ListRecord) -> Result<TaskList> {
    Ok(TaskList {
        id: parse_id(&record.id, "task list")?,
        name: record.name,
        color: record.color,
        is_default: record.is_default,
        created_at: parse_timestamp(&record.created_at, "task list creation")?,
        updated_at: parse_timestamp(&record.updated_at, "task list update")?,
    })
}

fn to_category(record: CategoryRecord) -> Result<TaskCategory> {
    Ok(TaskCategory {
        id: parse_id(&record.id, "task category")?,
        name: record.name,
        created_at: parse_timestamp(&record.created_at, "task category creation")?,
    })
}

fn list_constraint_error(operation: &str, error: rusqlite::Error) -> PccError {
    let message = error.to_string();
    if message.contains("UNIQUE constraint failed: task_lists.name") {
        return PccError::conflict("A task list with that name already exists.");
    }
    if message.contains("idx_task_lists_single_default") {
        return PccError::internal(
            "The database rejected a second default task list. This is an invariant violation.",
        );
    }
    db_error(operation, error)
}

fn category_constraint_error(operation: &str, error: rusqlite::Error) -> PccError {
    let message = error.to_string();
    if message.contains("UNIQUE constraint failed: task_categories.name") {
        return PccError::conflict("A category with that name already exists.");
    }
    db_error(operation, error)
}

fn delete_task_rows(transaction: &Transaction<'_>, id: &str) -> Result<()> {
    transaction
        .execute("DELETE FROM tasks WHERE id = ?1", params![id])
        .map_err(|error| db_error("delete task", error))?;
    remove_unused_tags(transaction)?;
    Ok(())
}

fn remove_unused_tags(transaction: &Transaction<'_>) -> Result<()> {
    transaction
        .execute(
            "DELETE FROM tags
             WHERE NOT EXISTS (SELECT 1 FROM task_tags WHERE task_tags.tag_id = tags.id)
               AND NOT EXISTS (SELECT 1 FROM journal_entry_tags WHERE journal_entry_tags.tag_id = tags.id)",
            [],
        )
        .map_err(|error| db_error("remove unused tags", error))?;
    Ok(())
}

fn ensure_tag(transaction: &Transaction<'_>, name: &str, now: &DateTime<Utc>) -> Result<String> {
    let existing: Option<String> = transaction
        .query_row(
            "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
            params![name],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| db_error("find task tag", error))?;
    if let Some(existing) = existing {
        return Ok(existing);
    }

    let id = Uuid::new_v4().to_string();
    transaction
        .execute(
            "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
            params![id, name, format_timestamp(now)],
        )
        .map_err(|error| db_error("create task tag", error))?;
    Ok(id)
}

fn upsert_task(transaction: &Transaction<'_>, task: &Task) -> Result<()> {
    for subtask in &task.subtasks {
        if subtask.task_id != task.id {
            return Err(PccError::internal(
                "A subtask was supplied with a mismatched parent task id.",
            ));
        }
    }

    let list_id = task.list_id.to_string();
    let category_id = task.category_id.map(|id| id.to_string());
    let recurrence_source_id = task.recurrence_source_id.map(|id| id.to_string());
    let completed_at = task.completed_at.as_ref().map(format_timestamp);
    let due_date = task
        .due_date
        .map(|date| date.format("%Y-%m-%d").to_string());

    transaction
        .execute(
            "INSERT INTO tasks (
                id, title, notes, list_id, category_id, priority, due_date, recurrence,
                recurrence_source_id, completed_at, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(id) DO UPDATE SET
                title = excluded.title,
                notes = excluded.notes,
                list_id = excluded.list_id,
                category_id = excluded.category_id,
                priority = excluded.priority,
                due_date = excluded.due_date,
                recurrence = excluded.recurrence,
                recurrence_source_id = excluded.recurrence_source_id,
                completed_at = excluded.completed_at,
                updated_at = excluded.updated_at",
            params![
                task.id.to_string(),
                task.title,
                task.notes,
                list_id,
                category_id,
                task.priority.as_str(),
                due_date,
                task.recurrence.as_str(),
                recurrence_source_id,
                completed_at,
                format_timestamp(&task.created_at),
                format_timestamp(&task.updated_at),
            ],
        )
        .map_err(|error| duplicate_task_error("save task", error))?;

    transaction
        .execute(
            "DELETE FROM task_tags WHERE task_id = ?1",
            params![task.id.to_string()],
        )
        .map_err(|error| db_error("clear task tags", error))?;
    transaction
        .execute(
            "DELETE FROM task_subtasks WHERE task_id = ?1",
            params![task.id.to_string()],
        )
        .map_err(|error| db_error("clear subtasks", error))?;

    for tag in &task.tags {
        let tag_id = ensure_tag(transaction, tag, &task.updated_at)?;
        transaction
            .execute(
                "INSERT INTO task_tags (task_id, tag_id) VALUES (?1, ?2)",
                params![task.id.to_string(), tag_id],
            )
            .map_err(|error| db_error("attach task tag", error))?;
    }

    for subtask in &task.subtasks {
        transaction
            .execute(
                "INSERT INTO task_subtasks (
                    id, task_id, title, completed, position, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    subtask.id.to_string(),
                    subtask.task_id.to_string(),
                    subtask.title,
                    subtask.completed,
                    subtask.position,
                    format_timestamp(&subtask.created_at),
                    format_timestamp(&subtask.updated_at),
                ],
            )
            .map_err(|error| db_error("save subtask", error))?;
    }

    remove_unused_tags(transaction)?;
    Ok(())
}

fn count_to_u32(value: i64, label: &str) -> Result<u32> {
    u32::try_from(value)
        .map_err(|_| PccError::Database(format!("Task counter {label} overflowed: {value}")))
}

impl TaskRepository for SqliteTaskRepository {
    fn lists(&self) -> Result<Vec<TaskList>> {
        self.database.with_connection(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT id, name, color, is_default, created_at, updated_at
                     FROM task_lists
                     ORDER BY created_at ASC, name COLLATE NOCASE ASC",
                )
                .map_err(|error| db_error("prepare task list query", error))?;
            let records = statement
                .query_map([], list_record)
                .map_err(|error| db_error("query task lists", error))?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| db_error("read task lists", error))?;
            records.into_iter().map(to_list).collect()
        })
    }

    fn list(&self, id: TaskListId) -> Result<Option<TaskList>> {
        self.database.with_connection(|connection| {
            let record = connection
                .query_row(
                    "SELECT id, name, color, is_default, created_at, updated_at
                     FROM task_lists WHERE id = ?1",
                    params![id.to_string()],
                    list_record,
                )
                .optional()
                .map_err(|error| db_error("load task list", error))?;
            record.map(to_list).transpose()
        })
    }

    fn save_list(&self, list: &TaskList) -> Result<()> {
        self.database.with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO task_lists (
                        id, name, color, is_default, created_at, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(id) DO UPDATE SET
                        name = excluded.name,
                        color = excluded.color,
                        updated_at = excluded.updated_at",
                    params![
                        list.id.to_string(),
                        list.name,
                        list.color,
                        list.is_default,
                        format_timestamp(&list.created_at),
                        format_timestamp(&list.updated_at),
                    ],
                )
                .map_err(|error| list_constraint_error("save task list", error))?;
            Ok(())
        })
    }

    fn delete_list(&self, id: TaskListId) -> Result<()> {
        self.database.with_connection(|connection| {
            let list = connection
                .query_row(
                    "SELECT is_default FROM task_lists WHERE id = ?1",
                    params![id.to_string()],
                    |row| row.get::<_, bool>(0),
                )
                .optional()
                .map_err(|error| db_error("check task list before delete", error))?;
            let Some(is_default) = list else {
                return Err(PccError::not_found("That task list no longer exists."));
            };
            if is_default {
                return Err(PccError::conflict(
                    "The default Inbox list cannot be deleted. Rename it instead if needed.",
                ));
            }

            let task_count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM tasks WHERE list_id = ?1",
                    params![id.to_string()],
                    |row| row.get(0),
                )
                .map_err(|error| db_error("count tasks in list", error))?;
            if task_count > 0 {
                return Err(PccError::conflict(
                    "That list still contains tasks. Move or delete them before deleting the list.",
                ));
            }

            connection
                .execute(
                    "DELETE FROM task_lists WHERE id = ?1",
                    params![id.to_string()],
                )
                .map_err(|error| db_error("delete task list", error))?;
            Ok(())
        })
    }

    fn categories(&self) -> Result<Vec<TaskCategory>> {
        self.database.with_connection(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT id, name, created_at
                     FROM task_categories
                     ORDER BY name COLLATE NOCASE ASC",
                )
                .map_err(|error| db_error("prepare category query", error))?;
            let records = statement
                .query_map([], category_record)
                .map_err(|error| db_error("query categories", error))?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| db_error("read categories", error))?;
            records.into_iter().map(to_category).collect()
        })
    }

    fn save_category(&self, category: &TaskCategory) -> Result<()> {
        self.database.with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO task_categories (id, name, created_at)
                     VALUES (?1, ?2, ?3)
                     ON CONFLICT(id) DO UPDATE SET name = excluded.name",
                    params![
                        category.id.to_string(),
                        category.name,
                        format_timestamp(&category.created_at),
                    ],
                )
                .map_err(|error| category_constraint_error("save category", error))?;
            Ok(())
        })
    }

    fn delete_category(&self, id: TaskCategoryId) -> Result<()> {
        self.database.with_connection(|connection| {
            connection
                .execute(
                    "DELETE FROM task_categories WHERE id = ?1",
                    params![id.to_string()],
                )
                .map_err(|error| db_error("delete category", error))?;
            Ok(())
        })
    }

    fn tags(&self) -> Result<Vec<String>> {
        self.database.with_connection(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT DISTINCT tags.name FROM tags
                     INNER JOIN task_tags ON task_tags.tag_id = tags.id
                     ORDER BY tags.name COLLATE NOCASE ASC",
                )
                .map_err(|error| db_error("prepare tag list", error))?;
            let tags = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|error| db_error("query tags", error))?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| db_error("read tags", error))?;
            Ok(tags)
        })
    }

    fn all_tags(&self) -> Result<Vec<String>> {
        self.database.with_connection(|connection| {
            let mut statement = connection
                .prepare("SELECT name FROM tags ORDER BY name COLLATE NOCASE ASC")
                .map_err(|error| db_error("prepare all tag list", error))?;
            let tags = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|error| db_error("query all tags", error))?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| db_error("read all tags", error))?;
            Ok(tags)
        })
    }

    fn rename_tag(&self, old: &str, new: &str) -> Result<()> {
        self.database.with_connection(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| db_error("start tag rename", error))?;
            let old_id: Option<String> = transaction
                .query_row(
                    "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
                    params![old],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| db_error("find tag to rename", error))?;
            let Some(old_id) = old_id else {
                return Err(PccError::not_found("That tag no longer exists."));
            };
            let new_id: Option<String> = transaction
                .query_row(
                    "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
                    params![new],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| db_error("find target tag", error))?;
            match new_id {
                Some(new_id) if new_id == old_id => {
                    transaction
                        .execute(
                            "UPDATE tags SET name = ?1 WHERE id = ?2",
                            params![new, old_id],
                        )
                        .map_err(|error| db_error("rename tag case", error))?;
                }
                Some(new_id) => {
                    transaction
                        .execute(
                            "INSERT OR IGNORE INTO task_tags (task_id, tag_id)
                             SELECT task_id, ?1 FROM task_tags WHERE tag_id = ?2",
                            params![new_id, old_id],
                        )
                        .map_err(|error| db_error("merge task tags", error))?;
                    transaction
                        .execute("DELETE FROM task_tags WHERE tag_id = ?1", params![old_id])
                        .map_err(|error| db_error("clear old task tags", error))?;
                    transaction
                        .execute(
                            "INSERT OR IGNORE INTO journal_entry_tags (entry_id, tag_id)
                             SELECT entry_id, ?1 FROM journal_entry_tags WHERE tag_id = ?2",
                            params![new_id, old_id],
                        )
                        .map_err(|error| db_error("merge journal tags", error))?;
                    transaction
                        .execute(
                            "DELETE FROM journal_entry_tags WHERE tag_id = ?1",
                            params![old_id],
                        )
                        .map_err(|error| db_error("clear old journal tags", error))?;
                    transaction
                        .execute("DELETE FROM tags WHERE id = ?1", params![old_id])
                        .map_err(|error| db_error("delete merged tag", error))?;
                }
                None => {
                    transaction
                        .execute(
                            "UPDATE tags SET name = ?1 WHERE id = ?2",
                            params![new, old_id],
                        )
                        .map_err(|error| db_error("rename tag", error))?;
                }
            }
            transaction
                .execute(
                    "UPDATE saved_task_views SET tag = ?1 WHERE tag = ?2 COLLATE NOCASE",
                    params![new, old],
                )
                .map_err(|error| db_error("update saved view tag", error))?;
            transaction
                .commit()
                .map_err(|error| db_error("commit tag rename", error))?;
            Ok(())
        })
    }

    fn delete_tag(&self, name: &str) -> Result<()> {
        self.database.with_connection(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| db_error("start tag delete", error))?;
            let tag_id: Option<String> = transaction
                .query_row(
                    "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
                    params![name],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| db_error("find tag to delete", error))?;
            let Some(tag_id) = tag_id else {
                return Err(PccError::not_found("That tag no longer exists."));
            };
            transaction
                .execute(
                    "UPDATE saved_task_views SET tag = NULL WHERE tag = ?1 COLLATE NOCASE",
                    params![name],
                )
                .map_err(|error| db_error("clear saved view tag", error))?;
            transaction
                .execute("DELETE FROM tags WHERE id = ?1", params![tag_id])
                .map_err(|error| db_error("delete tag", error))?;
            transaction
                .commit()
                .map_err(|error| db_error("commit tag delete", error))?;
            Ok(())
        })
    }

    fn tasks(&self, filter: &TaskFilter, reference_date: NaiveDate) -> Result<Vec<Task>> {
        self.database.with_connection(|connection| {
            let mut sql = String::from(TASK_SELECT);
            sql.push_str(" WHERE 1 = 1");
            let mut values: Vec<Value> = Vec::new();

            match filter.status {
                TaskStatusFilter::Open => sql.push_str(" AND completed_at IS NULL"),
                TaskStatusFilter::Completed => sql.push_str(" AND completed_at IS NOT NULL"),
                TaskStatusFilter::All => {}
            }

            match filter.due {
                DueFilter::Any => {}
                DueFilter::Today => {
                    sql.push_str(" AND due_date = ?");
                    values.push(Value::Text(reference_date.format("%Y-%m-%d").to_string()));
                }
                DueFilter::ThisWeek => {
                    let (week_start, week_end) = calendar_week_bounds(reference_date);
                    sql.push_str(" AND due_date BETWEEN ? AND ?");
                    values.push(Value::Text(week_start.format("%Y-%m-%d").to_string()));
                    values.push(Value::Text(week_end.format("%Y-%m-%d").to_string()));
                }
                DueFilter::Upcoming => {
                    sql.push_str(" AND due_date > ?");
                    values.push(Value::Text(reference_date.format("%Y-%m-%d").to_string()));
                }
                DueFilter::Overdue => {
                    sql.push_str(" AND due_date < ?");
                    values.push(Value::Text(reference_date.format("%Y-%m-%d").to_string()));
                }
                DueFilter::NoDue => sql.push_str(" AND due_date IS NULL"),
            }

            if let Some(list_id) = filter.list_id {
                sql.push_str(" AND list_id = ?");
                values.push(Value::Text(list_id.to_string()));
            }
            if let Some(category_id) = filter.category_id {
                sql.push_str(" AND category_id = ?");
                values.push(Value::Text(category_id.to_string()));
            }
            if let Some(priority) = filter.priority {
                sql.push_str(" AND priority = ?");
                values.push(Value::Text(priority.as_str().to_owned()));
            }
            if let Some(tag) = filter.tag.as_deref() {
                sql.push_str(
                    " AND EXISTS (
                        SELECT 1 FROM task_tags
                        INNER JOIN tags ON tags.id = task_tags.tag_id
                        WHERE task_tags.task_id = tasks.id
                          AND tags.name = ? COLLATE NOCASE
                    )",
                );
                values.push(Value::Text(tag.to_owned()));
            }
            if let Some(search) = filter.search.as_deref() {
                sql.push_str(
                    " AND (instr(lower(title), lower(?)) > 0 OR instr(lower(notes), lower(?)) > 0)",
                );
                values.push(Value::Text(search.to_owned()));
                values.push(Value::Text(search.to_owned()));
            }

            match filter.status {
                TaskStatusFilter::Completed => {
                    sql.push_str(" ORDER BY completed_at DESC, updated_at DESC");
                }
                _ => {
                    sql.push_str(
                        " ORDER BY
                            CASE WHEN due_date IS NULL THEN 1 ELSE 0 END ASC,
                            due_date ASC,
                            CASE priority
                                WHEN 'urgent' THEN 0
                                WHEN 'high' THEN 1
                                WHEN 'medium' THEN 2
                                ELSE 3
                            END ASC,
                            created_at ASC",
                    );
                }
            }

            if let Some(limit) = filter.limit {
                sql.push_str(" LIMIT ?");
                values.push(Value::Integer(i64::from(limit)));
            }

            let mut statement = connection
                .prepare(&sql)
                .map_err(|error| db_error("prepare task query", error))?;
            let records = statement
                .query_map(params_from_iter(values.iter()), task_record)
                .map_err(|error| db_error("query tasks", error))?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|error| db_error("read tasks", error))?;

            records
                .into_iter()
                .map(|record| hydrate_task(connection, record))
                .collect()
        })
    }

    fn task(&self, id: TaskId) -> Result<Option<Task>> {
        self.database.with_connection(|connection| {
            let sql = format!("{TASK_SELECT} WHERE id = ?1");
            query_optional_task(connection, &sql, &id.to_string())
        })
    }

    fn save_task(&self, task: &Task) -> Result<()> {
        self.database.with_connection(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| db_error("begin task transaction", error))?;
            upsert_task(&transaction, task)?;
            transaction
                .commit()
                .map_err(|error| db_error("commit task transaction", error))
        })
    }

    fn save_completion(&self, task: &Task, successor: Option<&Task>) -> Result<()> {
        self.database.with_connection(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| db_error("begin completion transaction", error))?;
            upsert_task(&transaction, task)?;
            if let Some(successor) = successor {
                upsert_task(&transaction, successor)?;
            }
            transaction
                .commit()
                .map_err(|error| db_error("commit completion transaction", error))
        })
    }

    fn delete_task(&self, id: TaskId) -> Result<()> {
        self.database.with_connection(|connection| {
            let transaction = connection
                .transaction()
                .map_err(|error| db_error("begin delete transaction", error))?;
            delete_task_rows(&transaction, &id.to_string())?;
            transaction
                .commit()
                .map_err(|error| db_error("commit delete transaction", error))
        })
    }

    fn counts(&self, reference_date: NaiveDate) -> Result<TaskCounts> {
        self.database.with_connection(|connection| {
            let (week_start, week_end) = calendar_week_bounds(reference_date);
            let today = reference_date.format("%Y-%m-%d").to_string();
            let week_start = week_start.format("%Y-%m-%d").to_string();
            let week_end = week_end.format("%Y-%m-%d").to_string();

            let (open, due_today, due_this_week, overdue, completed): (i64, i64, i64, i64, i64) =
                connection
                    .query_row(
                        "SELECT
                            COALESCE(SUM(CASE WHEN completed_at IS NULL THEN 1 ELSE 0 END), 0),
                            COALESCE(SUM(CASE
                                WHEN completed_at IS NULL AND due_date = ?1 THEN 1 ELSE 0 END), 0),
                            COALESCE(SUM(CASE
                                WHEN completed_at IS NULL AND due_date BETWEEN ?2 AND ?3
                                THEN 1 ELSE 0 END), 0),
                            COALESCE(SUM(CASE
                                WHEN completed_at IS NULL AND due_date < ?1 THEN 1 ELSE 0 END), 0),
                            COALESCE(SUM(CASE WHEN completed_at IS NOT NULL THEN 1 ELSE 0 END), 0)
                         FROM tasks",
                        params![today, week_start, week_end],
                        |row| {
                            Ok((
                                row.get(0)?,
                                row.get(1)?,
                                row.get(2)?,
                                row.get(3)?,
                                row.get(4)?,
                            ))
                        },
                    )
                    .map_err(|error| db_error("count tasks", error))?;

            Ok(TaskCounts {
                open: count_to_u32(open, "open")?,
                due_today: count_to_u32(due_today, "due today")?,
                due_this_week: count_to_u32(due_this_week, "due this week")?,
                overdue: count_to_u32(overdue, "overdue")?,
                completed: count_to_u32(completed, "completed")?,
            })
        })
    }

    fn find_recurrence_successor(&self, source_id: TaskId) -> Result<Option<Task>> {
        self.database.with_connection(|connection| {
            let sql = format!("{TASK_SELECT} WHERE recurrence_source_id = ?1 LIMIT 1");
            query_optional_task(connection, &sql, &source_id.to_string())
        })
    }

    fn saved_views(&self) -> Result<Vec<SavedTaskView>> {
        self.database.with_connection(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT id, name, kind, list_id, search, category_id, priority, tag,                      created_at, updated_at FROM saved_task_views ORDER BY name COLLATE NOCASE",
                )
                .map_err(|error| db_error("prepare saved views", error))?;
            let rows = statement
                .query_map([], saved_view_record)
                .map_err(|error| db_error("query saved views", error))?;
            let mut views = Vec::new();
            for row in rows {
                views.push(hydrate_saved_view(row.map_err(|error| {
                    db_error("read saved view", error)
                })?)?);
            }
            Ok(views)
        })
    }

    fn save_saved_view(&self, view: &SavedTaskView) -> Result<()> {
        self.database.with_connection(|connection| {
            connection
                .execute(
                    "INSERT INTO saved_task_views                         (id, name, kind, list_id, search, category_id, priority, tag,                          created_at, updated_at)                      VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)                      ON CONFLICT(id) DO UPDATE SET name = excluded.name, kind = excluded.kind,                         list_id = excluded.list_id, search = excluded.search,                         category_id = excluded.category_id, priority = excluded.priority,                         tag = excluded.tag, updated_at = excluded.updated_at",
                    params![
                        view.id.to_string(),
                        view.name,
                        view.kind.as_str(),
                        view.list_id.map(|id| id.to_string()),
                        view.search,
                        view.category_id.map(|id| id.to_string()),
                        view.priority.map(TaskPriority::as_str),
                        view.tag,
                        format_timestamp(&view.created_at),
                        format_timestamp(&view.updated_at),
                    ],
                )
                .map_err(|error| db_error("save saved view", error))?;
            Ok(())
        })
    }

    fn delete_saved_view(&self, id: SavedTaskViewId) -> Result<()> {
        self.database.with_connection(|connection| {
            connection
                .execute(
                    "DELETE FROM saved_task_views WHERE id = ?1",
                    [id.to_string()],
                )
                .map_err(|error| db_error("delete saved view", error))?;
            Ok(())
        })
    }
}

#[derive(Debug)]
struct SavedViewRecord {
    id: SavedTaskViewId,
    name: String,
    kind: String,
    list_id: Option<String>,
    search: String,
    category_id: Option<String>,
    priority: Option<String>,
    tag: Option<String>,
    created_at: String,
    updated_at: String,
}

fn saved_view_record(row: &Row<'_>) -> rusqlite::Result<SavedViewRecord> {
    let id: String = row.get("id")?;
    Ok(SavedViewRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        kind: row.get("kind")?,
        list_id: row.get("list_id")?,
        search: row.get("search")?,
        category_id: row.get("category_id")?,
        priority: row.get("priority")?,
        tag: row.get("tag")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_saved_view(record: SavedViewRecord) -> Result<SavedTaskView> {
    let list_id = record
        .list_id
        .as_deref()
        .map(|value| {
            value
                .parse()
                .map_err(|error| PccError::Database(format!("Invalid saved view list id: {error}")))
        })
        .transpose()?;
    let category_id = record
        .category_id
        .as_deref()
        .map(|value| {
            value.parse().map_err(|error| {
                PccError::Database(format!("Invalid saved view category id: {error}"))
            })
        })
        .transpose()?;
    let priority = record
        .priority
        .as_deref()
        .map(|value| {
            TaskPriority::from_storage(value)
                .ok_or_else(|| PccError::Database(format!("Invalid saved view priority: {value}")))
        })
        .transpose()?;
    Ok(SavedTaskView {
        id: record.id,
        name: record.name,
        kind: SavedTaskViewKind::from_storage(&record.kind).ok_or_else(|| {
            PccError::Database(format!("Invalid saved view kind: {}", record.kind))
        })?,
        list_id,
        search: record.search,
        category_id,
        priority,
        tag: record.tag,
        created_at: parse_timestamp(&record.created_at, "saved view creation")?,
        updated_at: parse_timestamp(&record.updated_at, "saved view update")?,
    })
}
