//! Task, list, category, tag and saved-view actions for the AI layer.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_tasks::{
    SavedTaskViewDraft, SavedTaskViewId, SavedTaskViewKind, SubtaskDraft, TaskCategoryId,
    TaskDraft, TaskFilter, TaskId, TaskListId, TaskPriority, TaskRecurrence, TaskStatusFilter,
};
use serde_json::{Value, json};

use super::{
    AppAction, AppOp, ReadQuery, apply_optional_date, apply_string, ensure_allowed, error_text,
    required_id, required_text,
};
use crate::state::Workspace;

const TASK_FIELDS: &[&str] = &[
    "title",
    "notes",
    "list_id",
    "category_id",
    "priority",
    "due_date",
    "recurrence",
    "tags",
    "subtasks",
];
const LIST_FIELDS: &[&str] = &["name", "color"];
const CATEGORY_FIELDS: &[&str] = &["name"];
const SAVED_VIEW_FIELDS: &[&str] = &[
    "name",
    "kind",
    "list_id",
    "search",
    "category_id",
    "priority",
    "tag",
];

/// A validated task-related operation.
#[derive(Clone, Debug)]
pub(crate) enum TaskOp {
    TaskCreate(TaskDraft),
    TaskUpdate {
        id: TaskId,
        draft: TaskDraft,
    },
    TaskDelete {
        id: TaskId,
    },
    TaskSetCompleted {
        id: TaskId,
        completed: bool,
    },
    ListCreate {
        name: String,
        color: String,
    },
    ListUpdate {
        id: TaskListId,
        name: String,
        color: String,
    },
    ListDelete {
        id: TaskListId,
    },
    CategoryCreate {
        name: String,
    },
    CategoryUpdate {
        id: TaskCategoryId,
        name: String,
    },
    CategoryDelete {
        id: TaskCategoryId,
    },
    TagRename {
        old: String,
        new: String,
    },
    TagDelete {
        name: String,
    },
    SavedViewCreate(SavedTaskViewDraft),
    SavedViewUpdate {
        id: SavedTaskViewId,
        draft: SavedTaskViewDraft,
    },
    SavedViewDelete {
        id: SavedTaskViewId,
    },
}

/// Read task resources. The parent applies id/query/limit filters.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    today: NaiveDate,
    _query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "tasks" => workspace
            .tasks
            .tasks(
                &TaskFilter {
                    status: TaskStatusFilter::All,
                    ..TaskFilter::default()
                },
                today,
            )
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "task_lists" => workspace
            .tasks
            .lists()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "task_categories" => workspace
            .tasks
            .categories()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "task_tags" => workspace
            .tasks
            .all_tags()
            .map_err(error_text)?
            .into_iter()
            .map(|tag| json!({"tag": tag}))
            .collect(),
        "task_saved_views" => workspace
            .tasks
            .saved_views()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "task_counts" => {
            let counts = workspace.tasks.counts(today).map_err(error_text)?;
            vec![json!({
                "id": "task_counts",
                "open": counts.open,
                "due_today": counts.due_today,
                "due_this_week": counts.due_this_week,
                "overdue": counts.overdue,
                "completed": counts.completed,
            })]
        }
        _ => {
            return Err(format!(
                "Unknown task resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one task operation from app_apply.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "tasks.create" => plan_task_create(arguments, workspace)?,
        "tasks.update" => plan_task_update(arguments, workspace)?,
        "tasks.delete" => plan_task_delete(arguments, workspace)?,
        "tasks.set_completed" => plan_task_complete(arguments, workspace)?,
        "tasks.list.create" => {
            ensure_allowed(arguments, LIST_FIELDS)?;
            let name = required_text(arguments, "name")?;
            let color = required_text(arguments, "color")?;
            AppOp {
                action: AppAction::Tasks(TaskOp::ListCreate {
                    name: name.clone(),
                    color: color.clone(),
                }),
                preview: format!("Create task list '{name}' ({color})"),
                destructive: false,
            }
        }
        "tasks.list.update" => {
            ensure_allowed(arguments, LIST_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let existing = workspace
                .tasks
                .lists()
                .map_err(error_text)?
                .into_iter()
                .find(|list| list.id == id)
                .ok_or_else(|| "That task list no longer exists.".to_owned())?;
            let mut name = existing.name.clone();
            let mut color = existing.color.clone();
            apply_string(arguments, "name", &mut name)?;
            apply_string(arguments, "color", &mut color)?;
            AppOp {
                action: AppAction::Tasks(TaskOp::ListUpdate { id, name, color }),
                preview: format!("Update task list '{}'", existing.name),
                destructive: false,
            }
        }
        "tasks.list.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let existing = workspace
                .tasks
                .lists()
                .map_err(error_text)?
                .into_iter()
                .find(|list| list.id == id)
                .ok_or_else(|| "That task list no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Tasks(TaskOp::ListDelete { id }),
                preview: format!(
                    "Delete task list '{}'. Non-empty lists are protected. This cannot be undone.",
                    existing.name
                ),
                destructive: true,
            }
        }
        "tasks.category.create" => {
            ensure_allowed(arguments, CATEGORY_FIELDS)?;
            let name = required_text(arguments, "name")?;
            AppOp {
                action: AppAction::Tasks(TaskOp::CategoryCreate { name: name.clone() }),
                preview: format!("Create task category '{name}'"),
                destructive: false,
            }
        }
        "tasks.category.update" => {
            ensure_allowed(arguments, CATEGORY_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let existing = workspace
                .tasks
                .categories()
                .map_err(error_text)?
                .into_iter()
                .find(|category| category.id == id)
                .ok_or_else(|| "That task category no longer exists.".to_owned())?;
            let name = required_text(arguments, "name")?;
            AppOp {
                action: AppAction::Tasks(TaskOp::CategoryUpdate {
                    id,
                    name: name.clone(),
                }),
                preview: format!("Rename task category '{}' to '{name}'", existing.name),
                destructive: false,
            }
        }
        "tasks.category.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let existing = workspace
                .tasks
                .categories()
                .map_err(error_text)?
                .into_iter()
                .find(|category| category.id == id)
                .ok_or_else(|| "That task category no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Tasks(TaskOp::CategoryDelete { id }),
                preview: format!(
                    "Delete task category '{}'. Tasks in it become uncategorised. This cannot be undone.",
                    existing.name
                ),
                destructive: true,
            }
        }
        "tasks.tag.rename" => {
            ensure_allowed(arguments, &["old", "new"])?;
            let old = required_text(arguments, "old")?;
            let new = required_text(arguments, "new")?;
            AppOp {
                action: AppAction::Tasks(TaskOp::TagRename {
                    old: old.clone(),
                    new: new.clone(),
                }),
                preview: format!("Rename tag '{old}' to '{new}'"),
                destructive: false,
            }
        }
        "tasks.tag.delete" => {
            ensure_allowed(arguments, &["name"])?;
            let name = required_text(arguments, "name")?;
            AppOp {
                action: AppAction::Tasks(TaskOp::TagDelete { name: name.clone() }),
                preview: format!(
                    "Delete tag '{name}' from tasks and journal entries. This cannot be undone."
                ),
                destructive: true,
            }
        }
        "tasks.saved_view.create" => plan_saved_view_create(arguments)?,
        "tasks.saved_view.update" => plan_saved_view_update(arguments, workspace)?,
        "tasks.saved_view.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let existing = workspace
                .tasks
                .saved_views()
                .map_err(error_text)?
                .into_iter()
                .find(|view| view.id == id)
                .ok_or_else(|| "That saved view no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Tasks(TaskOp::SavedViewDelete { id }),
                preview: format!(
                    "Delete saved task view '{}'. This cannot be undone.",
                    existing.name
                ),
                destructive: true,
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved task operation.
pub(crate) fn execute(
    operation: TaskOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        TaskOp::TaskCreate(draft) => {
            let task = workspace
                .tasks
                .create_task(draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": task.id.to_string(), "title": task.title}))
        }
        TaskOp::TaskUpdate { id, draft } => {
            let task = workspace
                .tasks
                .update_task(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": task.id.to_string(), "title": task.title}))
        }
        TaskOp::TaskDelete { id } => {
            workspace.tasks.delete_task(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        TaskOp::TaskSetCompleted { id, completed } => {
            let outcome = workspace
                .tasks
                .set_completed(id, completed, now, today)
                .map_err(error_text)?;
            Ok(json!({
                "status": if completed { "completed" } else { "reopened" },
                "id": outcome.task.id.to_string(),
                "title": outcome.task.title,
                "next_occurrence": outcome.next_task.as_ref().map(|task| task.id.to_string()),
            }))
        }
        TaskOp::ListCreate { name, color } => {
            let list = workspace
                .tasks
                .create_list(&name, &color, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": list.id.to_string(), "name": list.name}))
        }
        TaskOp::ListUpdate { id, name, color } => {
            let list = workspace
                .tasks
                .update_list(id, &name, &color, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": list.id.to_string(), "name": list.name}))
        }
        TaskOp::ListDelete { id } => {
            workspace.tasks.delete_list(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        TaskOp::CategoryCreate { name } => {
            let category = workspace
                .tasks
                .create_category(&name, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": category.id.to_string(), "name": category.name}))
        }
        TaskOp::CategoryUpdate { id, name } => {
            let category = workspace
                .tasks
                .update_category(id, &name, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": category.id.to_string(), "name": category.name}))
        }
        TaskOp::CategoryDelete { id } => {
            workspace.tasks.delete_category(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        TaskOp::TagRename { old, new } => {
            workspace.tasks.rename_tag(&old, &new).map_err(error_text)?;
            Ok(json!({"status": "renamed", "old": old, "new": new}))
        }
        TaskOp::TagDelete { name } => {
            workspace.tasks.delete_tag(&name).map_err(error_text)?;
            Ok(json!({"status": "deleted", "name": name}))
        }
        TaskOp::SavedViewCreate(draft) => {
            let view = workspace
                .tasks
                .create_saved_view(draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": view.id.to_string(), "name": view.name}))
        }
        TaskOp::SavedViewUpdate { id, draft } => {
            let view = workspace
                .tasks
                .update_saved_view(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": view.id.to_string(), "name": view.name}))
        }
        TaskOp::SavedViewDelete { id } => {
            workspace.tasks.delete_saved_view(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"tasks.create","access":"confirmation","fields":"title (required), notes, list_id (defaults to Inbox), category_id, priority (low/medium/high/urgent), due_date (YYYY-MM-DD), recurrence (none/daily/weekly/monthly), tags (array), subtasks (array of {id?, title, completed})","description":"Create a task."},
            {"type":"tasks.update","access":"confirmation","fields":"id (required) plus any task field; omitted fields are preserved; subtasks replaces lines if supplied","description":"Update a task. Completion state is managed with tasks.set_completed."},
            {"type":"tasks.delete","access":"destructive","fields":"id (required)","description":"Delete a task, its subtasks and links. Recurring successors are not removed."},
            {"type":"tasks.set_completed","access":"confirmation","fields":"id (required), completed (required boolean)","description":"Complete or reopen a task; completing a recurring task may create its next occurrence."},
            {"type":"tasks.list.create","access":"confirmation","fields":"name (required), color (required #RRGGBB)","description":"Create a task list."},
            {"type":"tasks.list.update","access":"confirmation","fields":"id (required), name, color","description":"Rename/recolor a task list."},
            {"type":"tasks.list.delete","access":"destructive","fields":"id (required)","description":"Delete an empty non-default task list."},
            {"type":"tasks.category.create","access":"confirmation","fields":"name (required)","description":"Create a task category."},
            {"type":"tasks.category.update","access":"confirmation","fields":"id (required), name (required)","description":"Rename a task category."},
            {"type":"tasks.category.delete","access":"destructive","fields":"id (required)","description":"Delete a task category; tasks become uncategorised."},
            {"type":"tasks.tag.rename","access":"confirmation","fields":"old (required), new (required)","description":"Rename a shared tag; an existing target merges."},
            {"type":"tasks.tag.delete","access":"destructive","fields":"name (required)","description":"Delete a shared tag from tasks and journal entries."},
            {"type":"tasks.saved_view.create","access":"confirmation","fields":"name (required), kind (all_open/today/this_week/upcoming/overdue/completed/list), list_id, search, category_id, priority, tag","description":"Create a saved task view."},
            {"type":"tasks.saved_view.update","access":"confirmation","fields":"id (required) plus any saved-view field","description":"Update a saved task view."},
            {"type":"tasks.saved_view.delete","access":"destructive","fields":"id (required)","description":"Delete a saved task view."}
        ]
    })
}

fn plan_task_create(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, TASK_FIELDS)?;
    let title = required_text(arguments, "title")?;
    let list_id = match arguments.get("list_id") {
        None | Some(Value::Null) => workspace.tasks.default_list().map_err(error_text)?.id,
        Some(Value::String(value)) => value
            .parse::<TaskListId>()
            .map_err(|_| "The field 'list_id' is not a valid task-list id.".to_owned())?,
        Some(_) => return Err("The field 'list_id' must be an id string or null.".to_owned()),
    };
    let mut draft = TaskDraft::new(list_id);
    draft.title = title.clone();
    apply_task_fields(arguments, &mut draft)?;
    Ok(AppOp {
        action: AppAction::Tasks(TaskOp::TaskCreate(draft)),
        preview: format!("Create task '{title}'"),
        destructive: false,
    })
}

fn plan_task_update(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, TASK_FIELDS)?;
    let id = required_id(arguments, "id")?;
    let existing = workspace
        .tasks
        .task(id)
        .map_err(error_text)?
        .ok_or_else(|| "That task no longer exists.".to_owned())?;
    let mut draft = TaskDraft::from_task(&existing);
    let fields = apply_task_fields(arguments, &mut draft)?;
    let preview = format!("Update task '{}'{}", existing.title, field_summary(&fields));
    Ok(AppOp {
        action: AppAction::Tasks(TaskOp::TaskUpdate { id, draft }),
        preview,
        destructive: false,
    })
}

fn plan_task_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = required_id(arguments, "id")?;
    let task = workspace
        .tasks
        .task(id)
        .map_err(error_text)?
        .ok_or_else(|| "That task no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Tasks(TaskOp::TaskDelete { id }),
        preview: format!("Delete task '{}'. This cannot be undone.", task.title),
        destructive: true,
    })
}

fn plan_task_complete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["id", "completed"])?;
    let id = required_id(arguments, "id")?;
    let completed = arguments
        .get("completed")
        .and_then(Value::as_bool)
        .ok_or_else(|| "The field 'completed' is required and must be true or false.".to_owned())?;
    let task = workspace
        .tasks
        .task(id)
        .map_err(error_text)?
        .ok_or_else(|| "That task no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Tasks(TaskOp::TaskSetCompleted { id, completed }),
        preview: if completed {
            format!(
                "Mark task '{}' complete{}",
                task.title,
                if task.recurrence != TaskRecurrence::None {
                    " (this may create its next recurring occurrence)"
                } else {
                    ""
                }
            )
        } else {
            format!("Reopen task '{}'", task.title)
        },
        destructive: false,
    })
}

fn plan_saved_view_create(arguments: &Value) -> Result<AppOp, String> {
    ensure_allowed(arguments, SAVED_VIEW_FIELDS)?;
    let name = required_text(arguments, "name")?;
    let kind = parse_view_kind(arguments)?;
    let mut draft = SavedTaskViewDraft {
        name: name.clone(),
        kind,
        list_id: None,
        search: String::new(),
        category_id: None,
        priority: None,
        tag: None,
    };
    apply_saved_view_fields(arguments, &mut draft)?;
    Ok(AppOp {
        action: AppAction::Tasks(TaskOp::SavedViewCreate(draft)),
        preview: format!("Create saved task view '{name}'"),
        destructive: false,
    })
}

fn plan_saved_view_update(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, SAVED_VIEW_FIELDS)?;
    let id = required_id(arguments, "id")?;
    let view = workspace
        .tasks
        .saved_views()
        .map_err(error_text)?
        .into_iter()
        .find(|view| view.id == id)
        .ok_or_else(|| "That saved view no longer exists.".to_owned())?;
    let mut draft = SavedTaskViewDraft {
        name: view.name.clone(),
        kind: view.kind,
        list_id: view.list_id,
        search: view.search.clone(),
        category_id: view.category_id,
        priority: view.priority,
        tag: view.tag.clone(),
    };
    let fields = apply_saved_view_fields(arguments, &mut draft)?;
    Ok(AppOp {
        action: AppAction::Tasks(TaskOp::SavedViewUpdate { id, draft }),
        preview: format!(
            "Update saved task view '{}'{}",
            view.name,
            field_summary(&fields)
        ),
        destructive: false,
    })
}

fn apply_task_fields(arguments: &Value, draft: &mut TaskDraft) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if let Some(value) = arguments.get("title") {
        draft.title = value
            .as_str()
            .ok_or_else(|| "The field 'title' must be a string.".to_owned())?
            .to_owned();
        fields.push("title".to_owned());
    }
    if let Some(value) = arguments.get("notes") {
        draft.notes = value
            .as_str()
            .ok_or_else(|| "The field 'notes' must be a string.".to_owned())?
            .to_owned();
        fields.push("notes".to_owned());
    }
    if let Some(value) = arguments.get("list_id") {
        draft.list_id = value
            .as_str()
            .ok_or_else(|| "The field 'list_id' must be an id string.".to_owned())?
            .parse()
            .map_err(|_| "The field 'list_id' is not a valid task-list id.".to_owned())?;
        fields.push("list_id".to_owned());
    }
    if let Some(value) = arguments.get("category_id") {
        draft.category_id =
            match value {
                Value::Null => None,
                Value::String(value) => Some(value.parse().map_err(|_| {
                    "The field 'category_id' is not a valid category id.".to_owned()
                })?),
                _ => return Err("The field 'category_id' must be an id string or null.".to_owned()),
            };
        fields.push("category_id".to_owned());
    }
    if let Some(value) = arguments.get("priority") {
        let text = value
            .as_str()
            .ok_or_else(|| "The field 'priority' must be a string.".to_owned())?;
        draft.priority = TaskPriority::from_storage(text)
            .ok_or_else(|| "Priority must be low, medium, high or urgent.".to_owned())?;
        fields.push("priority".to_owned());
    }
    if arguments.get("due_date").is_some() {
        apply_optional_date(arguments, "due_date", &mut draft.due_date)?;
        fields.push("due_date".to_owned());
    }
    if let Some(value) = arguments.get("recurrence") {
        let text = value
            .as_str()
            .ok_or_else(|| "The field 'recurrence' must be a string.".to_owned())?;
        draft.recurrence = TaskRecurrence::from_storage(text)
            .ok_or_else(|| "Recurrence must be none, daily, weekly or monthly.".to_owned())?;
        fields.push("recurrence".to_owned());
    }
    if let Some(value) = arguments.get("tags") {
        draft.tags = parse_string_array(value, "tags")?;
        fields.push("tags".to_owned());
    }
    if let Some(value) = arguments.get("subtasks") {
        draft.subtasks = parse_subtasks(value)?;
        fields.push("subtasks".to_owned());
    }
    Ok(fields)
}

fn parse_subtasks(value: &Value) -> Result<Vec<SubtaskDraft>, String> {
    let lines = value
        .as_array()
        .ok_or_else(|| "The field 'subtasks' must be an array.".to_owned())?;
    let mut result = Vec::with_capacity(lines.len());
    for line in lines {
        ensure_allowed(line, &["id", "title", "completed"])?;
        let id = match line.get("id") {
            None | Some(Value::Null) => None,
            Some(Value::String(value)) => Some(
                value
                    .parse()
                    .map_err(|_| "A subtask id is not valid.".to_owned())?,
            ),
            Some(_) => return Err("The subtask 'id' must be an id string or null.".to_owned()),
        };
        let title = required_text(line, "title")?;
        let completed = line
            .get("completed")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        result.push(SubtaskDraft {
            id,
            title,
            completed,
        });
    }
    Ok(result)
}

fn apply_saved_view_fields(
    arguments: &Value,
    draft: &mut SavedTaskViewDraft,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if arguments.get("name").is_some() {
        draft.name = required_text(arguments, "name")?;
        fields.push("name".to_owned());
    }
    if arguments.get("kind").is_some() {
        draft.kind = parse_view_kind(arguments)?;
        fields.push("kind".to_owned());
    }
    if let Some(value) = arguments.get("list_id") {
        draft.list_id = match value {
            Value::Null => None,
            Value::String(value) => Some(
                value
                    .parse()
                    .map_err(|_| "The field 'list_id' is not a valid task-list id.".to_owned())?,
            ),
            _ => return Err("The field 'list_id' must be an id string or null.".to_owned()),
        };
        fields.push("list_id".to_owned());
    }
    if apply_string(arguments, "search", &mut draft.search)? {
        fields.push("search".to_owned());
    }
    if let Some(value) = arguments.get("category_id") {
        draft.category_id =
            match value {
                Value::Null => None,
                Value::String(value) => Some(value.parse().map_err(|_| {
                    "The field 'category_id' is not a valid category id.".to_owned()
                })?),
                _ => return Err("The field 'category_id' must be an id string or null.".to_owned()),
            };
        fields.push("category_id".to_owned());
    }
    if let Some(value) = arguments.get("priority") {
        draft.priority = match value {
            Value::Null => None,
            Value::String(value) => Some(
                TaskPriority::from_storage(value)
                    .ok_or_else(|| "Priority must be low, medium, high or urgent.".to_owned())?,
            ),
            _ => return Err("The field 'priority' must be a string or null.".to_owned()),
        };
        fields.push("priority".to_owned());
    }
    if let Some(value) = arguments.get("tag") {
        draft.tag = match value {
            Value::Null => None,
            Value::String(value) => Some(value.clone()),
            _ => return Err("The field 'tag' must be a string or null.".to_owned()),
        };
        fields.push("tag".to_owned());
    }
    Ok(fields)
}

fn parse_view_kind(arguments: &Value) -> Result<SavedTaskViewKind, String> {
    let text = required_text(arguments, "kind")?;
    SavedTaskViewKind::from_storage(&text).ok_or_else(|| {
        "Kind must be all_open, today, this_week, upcoming, overdue, completed or list.".to_owned()
    })
}

fn parse_string_array(value: &Value, name: &str) -> Result<Vec<String>, String> {
    let values = value
        .as_array()
        .ok_or_else(|| format!("The field '{name}' must be an array of strings."))?;
    values
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("The field '{name}' must contain only strings."))
        })
        .collect()
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value)
        .map_err(|error| format!("Could not serialize local record: {error}"))
}

fn field_summary(fields: &[String]) -> String {
    if fields.is_empty() {
        String::new()
    } else {
        format!(" (fields: {})", fields.join(", "))
    }
}
