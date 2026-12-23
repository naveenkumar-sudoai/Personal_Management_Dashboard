//! Application tools exposed to the optional AI chat.
//!
//! Tool implementations call public domain services, never SQLite. The legacy
//! task tools remain as shortcuts; the full-app control surface lives in
//! `ai_control.rs` and routes every write or delete through explicit approval.

use chrono::{Duration, NaiveDate, Utc};
use pcc_integrations::{AiToolAccess, AiToolCall, AiToolDescriptor, AiToolResult};
use pcc_life::{GoalFilter, GoalStatusFilter, InventoryFilter, ProjectFilter, ProjectStatus};
use pcc_tasks::{DueFilter, TaskDraft, TaskFilter, TaskId, TaskPriority, TaskStatusFilter};
use serde_json::{Value, json};

use crate::state::Workspace;

const TASKS_SEARCH_SCHEMA: &str = r#"{"type":"object","properties":{"query":{"type":"string","description":"Text to match against task titles and notes. Omit or use a short phrase."},"status":{"type":"string","enum":["open","completed","all"],"description":"Defaults to open."},"limit":{"type":"integer","minimum":1,"maximum":25,"description":"Defaults to 10."}},"additionalProperties":false}"#;
const GOALS_LIST_SCHEMA: &str = r#"{"type":"object","properties":{"status":{"type":"string","enum":["active","completed","archived","all"],"description":"Defaults to active."},"limit":{"type":"integer","minimum":1,"maximum":20,"description":"Defaults to 10."}},"additionalProperties":false}"#;
const CALENDAR_SCHEMA: &str = r#"{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":31,"description":"Look-ahead window in local days; defaults to 7."},"limit":{"type":"integer","minimum":1,"maximum":30,"description":"Defaults to 15."}},"additionalProperties":false}"#;
const PROJECTS_SCHEMA: &str = r#"{"type":"object","properties":{"status":{"type":"string","enum":["active","paused","completed","archived","all"],"description":"Defaults to all."},"limit":{"type":"integer","minimum":1,"maximum":20,"description":"Defaults to 10."}},"additionalProperties":false}"#;
const JOURNAL_SCHEMA: &str = r#"{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":90,"description":"Look-back window in local days; defaults to 14."},"limit":{"type":"integer","minimum":1,"maximum":10,"description":"Defaults to 5."}},"additionalProperties":false}"#;
const INVENTORY_SCHEMA: &str = r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":25,"description":"Defaults to 10."}},"additionalProperties":false}"#;
const TASK_CREATE_SCHEMA: &str = r#"{"type":"object","properties":{"title":{"type":"string"},"notes":{"type":"string"},"due_date":{"type":"string","description":"Local date YYYY-MM-DD; omit for no due date."},"priority":{"type":"string","enum":["low","medium","high","urgent"]},"list":{"type":"string","description":"Exact task-list name; defaults to Inbox."},"tags":{"type":"array","items":{"type":"string"}}},"required":["title"],"additionalProperties":false}"#;
const TASK_UPDATE_SCHEMA: &str = r#"{"type":"object","properties":{"id":{"type":"string","description":"Task id from tasks_search."},"title":{"type":"string"},"notes":{"type":"string"},"due_date":{"type":["string","null"],"description":"YYYY-MM-DD, or null to clear."},"priority":{"type":"string","enum":["low","medium","high","urgent"]},"list":{"type":"string","description":"Exact task-list name."},"tags":{"type":"array","items":{"type":"string"}}},"required":["id"],"additionalProperties":false}"#;
const TASK_COMPLETE_SCHEMA: &str = r#"{"type":"object","properties":{"id":{"type":"string","description":"Task id from tasks_search."},"completed":{"type":"boolean","description":"True to complete, false to reopen."}},"required":["id","completed"],"additionalProperties":false}"#;

/// Tool metadata sent to an explicit chat request.
pub(crate) fn descriptors() -> Vec<AiToolDescriptor> {
    vec![
        AiToolDescriptor {
            name: "tasks_search",
            description: "Read matching task titles, completion state, due date, priority, list and tags. No notes or subtasks.",
            parameters_json: TASKS_SEARCH_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "goals_list",
            description: "Read goal titles, horizon, status, target date and milestone/task progress.",
            parameters_json: GOALS_LIST_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "calendar_upcoming",
            description: "Read upcoming local events in a short look-ahead window, with date, times and location.",
            parameters_json: CALENDAR_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "projects_list",
            description: "Read project names, status, target date and milestone counts.",
            parameters_json: PROJECTS_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "journal_recent",
            description: "Read recent journal entry titles, dates and tags. Entry bodies are not exposed.",
            parameters_json: JOURNAL_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "inventory_low_stock",
            description: "Read low-stock inventory item names, quantities, units and locations.",
            parameters_json: INVENTORY_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "tasks_create",
            description: "Propose creating a task. Requires explicit user approval before it is written.",
            parameters_json: TASK_CREATE_SCHEMA,
            access: AiToolAccess::RequiresConfirmation,
        },
        AiToolDescriptor {
            name: "tasks_update",
            description: "Propose changing a task title, notes, due date, priority, list or tags. Requires explicit user approval.",
            parameters_json: TASK_UPDATE_SCHEMA,
            access: AiToolAccess::RequiresConfirmation,
        },
        AiToolDescriptor {
            name: "tasks_complete",
            description: "Propose completing or reopening a task. Requires explicit user approval.",
            parameters_json: TASK_COMPLETE_SCHEMA,
            access: AiToolAccess::RequiresConfirmation,
        },
    ]
    .into_iter()
    .chain(crate::ai_control::descriptors())
    .collect()
}

/// Look up the safety class of a tool.
pub(crate) fn access_for(name: &str) -> Option<AiToolAccess> {
    if let Some(access) = crate::ai_control::access_for(name) {
        return Some(access);
    }
    descriptors()
        .into_iter()
        .find(|tool| tool.name == name)
        .map(|tool| tool.access)
}

/// A write action awaiting explicit confirmation.
#[derive(Clone, Debug)]
pub(crate) struct PendingAiWrite {
    /// Original provider call, used to return the result.
    pub(crate) call: AiToolCall,
    /// Validated plan to execute after approval.
    pub(crate) plan: WritePlan,
    /// Human-readable preview shown before approval.
    pub(crate) preview: String,
    /// Whether the plan includes a destructive operation.
    pub(crate) destructive: bool,
}

/// Validated local write plan.
#[derive(Clone, Debug)]
pub(crate) enum WritePlan {
    /// Create a task.
    CreateTask(TaskDraft),
    /// Update an existing task.
    UpdateTask { id: TaskId, draft: TaskDraft },
    /// Complete or reopen a task.
    SetTaskCompleted { id: TaskId, completed: bool },
    /// Apply a validated batch of full-app operations.
    AppBatch(Vec<crate::ai_control::AppOp>),
    /// Start a full local data export. The desktop approval flow handles this
    /// plan because it needs the app paths and configuration.
    ExportData,
}

impl WritePlan {
    /// Apply an approved plan and return a tool result.
    pub(crate) fn execute(
        self,
        workspace: &Workspace,
        now: chrono::DateTime<Utc>,
        today: NaiveDate,
    ) -> Result<AiToolResult, String> {
        let result = match self {
            Self::CreateTask(draft) => {
                let task = workspace
                    .tasks
                    .create_task(draft, now)
                    .map_err(error_text)?;
                json!({"status": "created", "id": task.id.to_string(), "title": task.title})
            }
            Self::UpdateTask { id, draft } => {
                let task = workspace
                    .tasks
                    .update_task(id, draft, now)
                    .map_err(error_text)?;
                json!({"status": "updated", "id": task.id.to_string(), "title": task.title})
            }
            Self::SetTaskCompleted { id, completed } => {
                let outcome = workspace
                    .tasks
                    .set_completed(id, completed, now, today)
                    .map_err(error_text)?;
                json!({
                    "status": if completed { "completed" } else { "reopened" },
                    "id": outcome.task.id.to_string(),
                    "title": outcome.task.title,
                    "next_occurrence": outcome.next_task.as_ref().map(|task| task.id.to_string()),
                })
            }
            Self::AppBatch(operations) => {
                crate::ai_control::execute_batch(operations, workspace, today)
            }
            Self::ExportData => {
                return Err(
                    "A full data export is started by the desktop approval flow, not executed as a data-module batch."
                        .to_owned(),
                );
            }
        };
        Ok(AiToolResult {
            content_json: result.to_string(),
        })
    }
}

/// Plan a write tool call for confirmation. This does not modify the database.
pub(crate) fn plan_write(
    name: &str,
    arguments_json: &str,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<PendingAiWrite, String> {
    if name == "app_apply" {
        return crate::ai_control::plan_apply(arguments_json, workspace, today);
    }
    if name == crate::ai_control::DATA_EXPORT {
        let arguments = parse_arguments(name, arguments_json)?;
        if arguments
            .as_object()
            .is_none_or(|object| !object.is_empty())
        {
            return Err("The tool data_export takes no arguments.".to_owned());
        }
        return Ok(PendingAiWrite {
            call: AiToolCall {
                id: String::new(),
                name: name.to_owned(),
                arguments_json: arguments_json.to_owned(),
            },
            plan: WritePlan::ExportData,
            preview: "Start a full local JSON export of all records, reminders, sanitized settings and the attachments manifest. API keys are not included; the export runs in the background.".to_owned(),
            destructive: false,
        });
    }
    let call = AiToolCall {
        id: String::new(),
        name: name.to_owned(),
        arguments_json: arguments_json.to_owned(),
    };
    let arguments = parse_arguments(name, arguments_json)?;
    let (plan, preview) = match name {
        "tasks_create" => plan_task_create(&arguments, workspace)?,
        "tasks_update" => plan_task_update(&arguments, workspace, today)?,
        "tasks_complete" => plan_task_complete(&arguments, workspace)?,
        _ => return Err(format!("The AI requested an unknown write tool: {name}")),
    };
    Ok(PendingAiWrite {
        call,
        plan,
        preview,
        destructive: false,
    })
}

/// Execute one read-only tool call.
pub(crate) fn execute(
    name: &str,
    arguments_json: &str,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<AiToolResult, String> {
    if name.starts_with("app_") {
        return crate::ai_control::execute(name, arguments_json, workspace, today);
    }
    let arguments = parse_arguments(name, arguments_json)?;
    let content = match name {
        "tasks_search" => tasks_search(&arguments, workspace, today)?,
        "goals_list" => goals_list(&arguments, workspace)?,
        "calendar_upcoming" => calendar_upcoming(&arguments, workspace, today)?,
        "projects_list" => projects_list(&arguments, workspace)?,
        "journal_recent" => journal_recent(&arguments, workspace, today)?,
        "inventory_low_stock" => inventory_low_stock(&arguments, workspace)?,
        "tasks_create" | "tasks_update" | "tasks_complete" | "data_export" => {
            return Err(format!(
                "The tool {name} requires explicit user confirmation."
            ));
        }
        _ => return Err(format!("The AI requested an unknown tool: {name}")),
    };
    Ok(AiToolResult {
        content_json: content.to_string(),
    })
}

fn tasks_search(
    arguments: &Value,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<Value, String> {
    let query = text_argument(arguments, "query").trim().to_owned();
    let status = match text_argument(arguments, "status")
        .to_ascii_lowercase()
        .as_str()
    {
        "completed" => TaskStatusFilter::Completed,
        "all" => TaskStatusFilter::All,
        _ => TaskStatusFilter::Open,
    };
    let limit = limit_argument(arguments, 10, 25)?;
    let tasks = workspace
        .tasks
        .tasks(
            &TaskFilter {
                status,
                due: DueFilter::Any,
                search: (!query.is_empty()).then_some(query.clone()),
                limit: Some(limit as u32),
                ..TaskFilter::default()
            },
            today,
        )
        .map_err(error_text)?;
    let lists = workspace.tasks.lists().map_err(error_text)?;
    let list_name = |id: pcc_tasks::TaskListId| {
        lists
            .iter()
            .find(|list| list.id == id)
            .map(|list| list.name.clone())
            .unwrap_or_default()
    };
    Ok(json!({
        "query": query,
        "tasks": tasks
            .iter()
            .map(|task| json!({
                "id": task.id.to_string(),
                "title": task.title,
                "completed": task.completed_at.is_some(),
                "due_date": task.due_date.map(|date| date.to_string()),
                "priority": task.priority.label(),
                "list": list_name(task.list_id),
                "tags": task.tags,
            }))
            .collect::<Vec<_>>(),
    }))
}

fn goals_list(arguments: &Value, workspace: &Workspace) -> Result<Value, String> {
    let status = match text_argument(arguments, "status")
        .to_ascii_lowercase()
        .as_str()
    {
        "completed" => GoalStatusFilter::Completed,
        "archived" => GoalStatusFilter::Archived,
        "all" => GoalStatusFilter::All,
        _ => GoalStatusFilter::Active,
    };
    let limit = limit_argument(arguments, 10, 20)?;
    let mut goals = workspace
        .goals
        .goals(&GoalFilter {
            status,
            horizon: None,
            search: String::new(),
        })
        .map_err(error_text)?;
    goals.truncate(limit);
    let mut rows = Vec::new();
    for goal in goals {
        let progress = workspace.goals.progress(goal.id).map_err(error_text)?;
        rows.push(json!({
            "title": goal.title,
            "horizon": goal.horizon.label(),
            "status": goal.status.label(),
            "target_date": goal.target_date.map(|date| date.to_string()),
            "milestones_completed": progress.milestone_completed,
            "milestones_total": progress.milestone_total,
            "tasks_completed": progress.task_completed,
            "tasks_total": progress.task_total,
        }));
    }
    Ok(json!({ "goals": rows }))
}

fn calendar_upcoming(
    arguments: &Value,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<Value, String> {
    let days = limit_argument(arguments, 7, 31)? as i64;
    let limit = limit_argument(arguments, 15, 30)?;
    let end = today + Duration::days(days);
    let mut occurrences = workspace
        .calendar
        .occurrences_between(today, end)
        .map_err(error_text)?;
    occurrences.truncate(limit);
    let rows: Vec<Value> = occurrences
        .iter()
        .map(|occurrence| {
            let event = &occurrence.event;
            json!({
                "title": event.title,
                "date": occurrence.date.to_string(),
                "start_minute": event.start_minute,
                "end_minute": event.end_minute,
                "location": event.location,
                "recurrence": event.recurrence.as_str(),
            })
        })
        .collect();
    Ok(json!({ "events": rows }))
}

fn projects_list(arguments: &Value, workspace: &Workspace) -> Result<Value, String> {
    let status = match text_argument(arguments, "status")
        .to_ascii_lowercase()
        .as_str()
    {
        "active" => Some(ProjectStatus::Active),
        "paused" => Some(ProjectStatus::Paused),
        "completed" => Some(ProjectStatus::Completed),
        "archived" => Some(ProjectStatus::Archived),
        _ => None,
    };
    let limit = limit_argument(arguments, 10, 20)?;
    let mut projects = workspace
        .projects
        .projects(&ProjectFilter {
            search: String::new(),
            status,
        })
        .map_err(error_text)?;
    projects.truncate(limit);
    let rows: Vec<Value> = projects
        .iter()
        .map(|project| {
            json!({
                "name": project.name,
                "status": project.status.label(),
                "target_date": project.target_date.map(|date| date.to_string()),
                "milestones_completed": project.completed_milestones(),
                "milestones_total": project.milestones.len(),
            })
        })
        .collect();
    Ok(json!({ "projects": rows }))
}

fn journal_recent(
    arguments: &Value,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<Value, String> {
    let days = limit_argument(arguments, 14, 90)? as i64;
    let limit = limit_argument(arguments, 5, 10)?;
    let mut entries = workspace
        .journal
        .entries(&pcc_life::JournalFilter {
            search: String::new(),
            from: Some(today - Duration::days(days)),
            to: Some(today),
        })
        .map_err(error_text)?;
    entries.truncate(limit);
    let rows: Vec<Value> = entries
        .iter()
        .map(|entry| {
            json!({
                "title": entry.title,
                "date": entry.entry_date.to_string(),
                "tags": entry.tags,
            })
        })
        .collect();
    Ok(json!({ "entries": rows }))
}

fn inventory_low_stock(arguments: &Value, workspace: &Workspace) -> Result<Value, String> {
    let limit = limit_argument(arguments, 10, 25)?;
    let mut items = workspace
        .inventory
        .items(&InventoryFilter::default())
        .map_err(error_text)?;
    items.retain(|item| item.is_low_stock());
    items.truncate(limit);
    let rows: Vec<Value> = items
        .iter()
        .map(|item| {
            json!({
                "name": item.name,
                "kind": item.kind.label(),
                "quantity": item.quantity,
                "unit": item.unit,
                "location": item.location,
                "low_stock": item.is_low_stock(),
            })
        })
        .collect();
    Ok(json!({ "items": rows }))
}

fn parse_arguments(name: &str, arguments_json: &str) -> Result<Value, String> {
    let arguments: Value = if arguments_json.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(arguments_json)
            .map_err(|error| format!("Invalid JSON arguments for {name}: {error}"))?
    };
    if !arguments.is_object() {
        return Err(format!("Arguments for {name} must be a JSON object."));
    }
    Ok(arguments)
}

fn required_text(arguments: &Value, name: &str) -> Result<String, String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("Missing required text field: {name}."))
}

fn optional_text(arguments: &Value, name: &str) -> Option<String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::trim)
        .map(str::to_owned)
}

fn optional_date(arguments: &Value, name: &str) -> Result<Option<NaiveDate>, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if value.trim().is_empty() => Ok(None),
        Some(Value::String(value)) => NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d")
            .map(Some)
            .map_err(|_| format!("{name} must be a local date in YYYY-MM-DD format.")),
        Some(_) => Err(format!("{name} must be a local date in YYYY-MM-DD format.")),
    }
}

fn optional_priority(arguments: &Value, name: &str) -> Result<Option<TaskPriority>, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => TaskPriority::from_storage(&value.to_ascii_lowercase())
            .map(Some)
            .ok_or_else(|| "Priority must be low, medium, high or urgent.".to_owned()),
        Some(_) => Err("Priority must be low, medium, high or urgent.".to_owned()),
    }
}

fn tag_argument(arguments: &Value) -> Result<Vec<String>, String> {
    match arguments.get("tags") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
                    .ok_or_else(|| "Every tag must be a non-empty string.".to_owned())
            })
            .collect(),
        Some(_) => Err("Tags must be an array of strings.".to_owned()),
    }
}

fn resolve_list(workspace: &Workspace, name: &str) -> Result<pcc_tasks::TaskListId, String> {
    let lists = workspace.tasks.lists().map_err(error_text)?;
    let name = name.trim();
    if name.is_empty() {
        return errors_as_string(
            workspace
                .tasks
                .default_list()
                .map(|list| list.id)
                .map_err(error_text),
        );
    }
    lists
        .iter()
        .find(|list| list.name.eq_ignore_ascii_case(name))
        .map(|list| list.id)
        .ok_or_else(|| format!("No task list named '{name}' was found."))
}

fn errors_as_string<T>(result: Result<T, String>) -> Result<T, String> {
    result
}

fn plan_task_create(
    arguments: &Value,
    workspace: &Workspace,
) -> Result<(WritePlan, String), String> {
    let title = required_text(arguments, "title")?;
    let list_name = optional_text(arguments, "list").unwrap_or_default();
    let list_id = resolve_list(workspace, &list_name)?;
    let mut draft = TaskDraft::new(list_id);
    draft.title = title.clone();
    draft.notes = optional_text(arguments, "notes").unwrap_or_default();
    draft.due_date = optional_date(arguments, "due_date")?;
    draft.priority = optional_priority(arguments, "priority")?.unwrap_or_default();
    draft.tags = tag_argument(arguments)?;
    let list = workspace
        .tasks
        .lists()
        .map_err(error_text)?
        .into_iter()
        .find(|list| list.id == list_id)
        .map(|list| list.name)
        .unwrap_or_else(|| "Inbox".to_owned());
    let preview = format!(
        "Create task '{}' in list '{}'{}{}",
        title,
        list,
        draft
            .due_date
            .map(|date| format!(", due {date}"))
            .unwrap_or_default(),
        if draft.tags.is_empty() {
            String::new()
        } else {
            format!(", tags {}", draft.tags.join(", "))
        }
    );
    Ok((WritePlan::CreateTask(draft), preview))
}

fn plan_task_update(
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<(WritePlan, String), String> {
    let id = required_text(arguments, "id")?;
    let id: TaskId = id
        .parse()
        .map_err(|_| "The task id is not valid.".to_owned())?;
    let task = workspace
        .tasks
        .task(id)
        .map_err(error_text)?
        .ok_or_else(|| "That task no longer exists.".to_owned())?;
    let mut draft = TaskDraft::from_task(&task);
    let mut changes = Vec::new();
    if arguments.get("title").is_some() {
        let title = required_text(arguments, "title")?;
        if title != draft.title {
            changes.push(format!("title -> '{title}'"));
        }
        draft.title = title;
    }
    if arguments.get("notes").is_some() {
        let notes = optional_text(arguments, "notes").unwrap_or_default();
        if notes != draft.notes {
            changes.push("notes changed".to_owned());
        }
        draft.notes = notes;
    }
    if arguments.get("due_date").is_some() {
        let due = optional_date(arguments, "due_date")?;
        if due != draft.due_date {
            changes.push(match due {
                Some(date) => format!("due -> {date}"),
                None => "due cleared".to_owned(),
            });
        }
        draft.due_date = due;
    }
    if arguments.get("priority").is_some()
        && let Some(priority) = optional_priority(arguments, "priority")?
    {
        if priority != draft.priority {
            changes.push(format!("priority -> {}", priority.label()));
        }
        draft.priority = priority;
    }
    if arguments.get("tags").is_some() {
        let tags = tag_argument(arguments)?;
        if tags != draft.tags {
            changes.push("tags changed".to_owned());
        }
        draft.tags = tags;
    }
    if arguments.get("list").is_some() {
        let list = resolve_list(
            workspace,
            &optional_text(arguments, "list").unwrap_or_default(),
        )?;
        if list != draft.list_id {
            changes.push("list changed".to_owned());
        }
        draft.list_id = list;
    }
    let preview = if changes.is_empty() {
        format!("No field changes for task '{}'", task.title)
    } else {
        format!("Update task '{}': {}", task.title, changes.join("; "))
    };
    Ok((WritePlan::UpdateTask { id, draft }, preview))
}

fn plan_task_complete(
    arguments: &Value,
    workspace: &Workspace,
) -> Result<(WritePlan, String), String> {
    let id = required_text(arguments, "id")?;
    let id: TaskId = id
        .parse()
        .map_err(|_| "The task id is not valid.".to_owned())?;
    let completed = arguments
        .get("completed")
        .and_then(Value::as_bool)
        .ok_or_else(|| "The completed field must be true or false.".to_owned())?;
    let task = workspace
        .tasks
        .task(id)
        .map_err(error_text)?
        .ok_or_else(|| "That task no longer exists.".to_owned())?;
    let preview = if completed {
        format!("Mark task '{}' complete", task.title)
    } else {
        format!("Reopen task '{}'", task.title)
    };
    Ok((WritePlan::SetTaskCompleted { id, completed }, preview))
}

fn text_argument(arguments: &Value, name: &str) -> String {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn limit_argument(arguments: &Value, default: usize, maximum: usize) -> Result<usize, String> {
    match arguments.get("limit") {
        None | Some(Value::Null) => Ok(default),
        Some(value) => value
            .as_u64()
            .map(|value| value.clamp(1, maximum as u64) as usize)
            .ok_or_else(|| "The limit must be a positive integer.".to_owned()),
    }
}

fn error_text(error: pcc_core::PccError) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use chrono::Utc;
    use pcc_core::AppPaths;
    use pcc_tasks::TaskDraft;

    use super::*;
    use pcc_integrations::tool_name_is_valid;

    fn workspace() -> (Workspace, AppPaths) {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("ai-tools-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::from_roots(root.join("config"), root.join("data"));
        let workspace = Workspace::open(&paths).expect("workspace");
        (workspace, paths)
    }

    #[test]
    fn registered_tools_never_allow_destructive_access_and_have_valid_schemas() {
        let tools = descriptors();
        assert!(!tools.is_empty());
        assert!(
            tools
                .iter()
                .any(|tool| tool.access == AiToolAccess::RequiresConfirmation)
        );
        for tool in tools {
            assert_ne!(tool.access, AiToolAccess::Destructive, "{}", tool.name);
            assert!(
                tool_name_is_valid(tool.name),
                "{} is not provider-compatible",
                tool.name
            );
            let schema: Value =
                serde_json::from_str(tool.parameters_json).expect("valid tool schema");
            assert_eq!(schema["type"], "object");
        }
    }

    #[test]
    fn read_only_task_tool_omits_notes_and_subtasks() {
        let (workspace, paths) = workspace();
        let inbox = workspace.tasks.default_list().expect("inbox");
        workspace
            .tasks
            .create_task(
                TaskDraft {
                    title: "Call the dentist".to_owned(),
                    notes: "private medical detail".to_owned(),
                    tags: vec!["health".to_owned()],
                    ..TaskDraft::new(inbox.id)
                },
                Utc::now(),
            )
            .expect("task");
        let result = execute(
            "tasks_search",
            r#"{"query":"dentist","limit":99}"#,
            &workspace,
            NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
        )
        .expect("tool");
        assert!(result.content_json.contains("Call the dentist"));
        assert!(!result.content_json.contains("private medical detail"));
        assert!(!result.content_json.contains("subtask"));
        assert!(
            execute(
                "not.a.tool",
                "{}",
                &workspace,
                NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()
            )
            .is_err()
        );
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn write_tools_plan_and_execute_only_after_confirmation() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        assert!(
            execute(
                "tasks_create",
                r#"{"title":"Blocked without confirmation"}"#,
                &workspace,
                today
            )
            .is_err()
        );
        let pending = plan_write(
            "tasks_create",
            r#"{"title":"AI created task","due_date":"2026-12-24","priority":"high","tags":["ai"]}"#,
            &workspace,
            today,
        )
        .expect("create plan");
        assert!(pending.preview.contains("AI created task"));
        let result = pending
            .plan
            .execute(&workspace, Utc::now(), today)
            .expect("execute create");
        let value: Value = serde_json::from_str(&result.content_json).expect("result json");
        let id: TaskId = value["id"].as_str().expect("id").parse().expect("task id");
        let task = workspace.tasks.task(id).expect("load").expect("task");
        assert_eq!(task.title, "AI created task");
        assert_eq!(task.priority, TaskPriority::High);

        let pending = plan_write(
            "tasks_update",
            &format!(r#"{{"id":"{id}","title":"AI renamed task","due_date":null}}"#),
            &workspace,
            today,
        )
        .expect("update plan");
        pending
            .plan
            .execute(&workspace, Utc::now(), today)
            .expect("execute update");
        let task = workspace.tasks.task(id).expect("load").expect("task");
        assert_eq!(task.title, "AI renamed task");
        assert_eq!(task.due_date, None);

        let pending = plan_write(
            "tasks_complete",
            &format!(r#"{{"id":"{id}","completed":true}}"#),
            &workspace,
            today,
        )
        .expect("complete plan");
        pending
            .plan
            .execute(&workspace, Utc::now(), today)
            .expect("execute complete");
        let task = workspace.tasks.task(id).expect("load").expect("task");
        assert!(task.completed_at.is_some());
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn app_control_exposes_catalog_read_and_apply_for_every_data_module() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let tools = descriptors();
        assert!(
            tools.iter().any(|tool| tool.name == "app_apply"
                && tool.access == AiToolAccess::RequiresConfirmation)
        );
        assert!(tools.iter().any(|tool| tool.name == "app_read"));
        assert!(tools.iter().any(|tool| tool.name == "app_catalog"));

        let result = execute("app_catalog", "{}", &workspace, today).expect("catalog");
        let catalog: Value = serde_json::from_str(&result.content_json).expect("catalog json");
        let operations = catalog["operations"].as_array().expect("operations");
        for operation in [
            "tasks.create",
            "goals.create",
            "calendar.event.create",
            "journal.save",
            "projects.create",
            "wellness.routine.create",
            "kitchen.supplement.create",
            "inventory.item.create",
        ] {
            assert!(
                operations
                    .iter()
                    .any(|item| item["type"].as_str() == Some(operation)),
                "missing operation {operation}"
            );
        }
        assert!(
            operations
                .iter()
                .any(|item| item["type"].as_str() == Some("tasks.delete")
                    && item["access"].as_str() == Some("destructive"))
        );
        let resources = catalog["resources"].as_array().expect("resources");
        for resource in [
            "tasks",
            "goals",
            "calendar_events",
            "journal_entries",
            "projects",
            "wellness_routines",
            "kitchen_supplements",
            "inventory_items",
        ] {
            assert!(
                resources
                    .iter()
                    .any(|item| item["name"].as_str() == Some(resource)),
                "missing resource {resource}"
            );
        }
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn app_apply_creates_records_across_every_data_module() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let arguments = json!({
            "operations": [
                {"type":"tasks.create","arguments":{"title":"AI task from full control","notes":"AI task notes"}},
                {"type":"goals.create","arguments":{"title":"AI goal from full control"}},
                {"type":"calendar.event.create","arguments":{"title":"AI event","event_date":"2026-12-24"}},
                {"type":"journal.save","arguments":{"entry_date":"2026-12-23","title":"AI journal","body":"AI body text"}},
                {"type":"projects.create","arguments":{"name":"AI project"}},
                {"type":"wellness.routine.create","arguments":{"name":"AI routine"}},
                {"type":"kitchen.supplement.create","arguments":{"name":"Magnesium","dosage":1.0,"unit":"capsule","schedule":"Before sleep","notes":"night"}},
                {"type":"inventory.item.create","arguments":{"name":"AI inventory item","kind":"tool","quantity":2.0,"unit":"pcs"}}
            ]
        })
        .to_string();
        let pending = plan_write("app_apply", &arguments, &workspace, today).expect("plan");
        assert!(!pending.destructive);
        let result = pending
            .plan
            .execute(&workspace, Utc::now(), today)
            .expect("execute");
        let value: Value = serde_json::from_str(&result.content_json).expect("result json");
        assert_eq!(value["changed"], true);
        let results = value["results"].as_array().expect("results");
        assert_eq!(results.len(), 8);
        assert!(results.iter().all(|result| result["status"] == "applied"));

        let read = |resource: &str| -> Value {
            let result = execute(
                "app_read",
                &json!({"resource": resource}).to_string(),
                &workspace,
                today,
            )
            .expect("read");
            serde_json::from_str(&result.content_json).expect("read json")
        };
        assert!(read("tasks")["items"][0]["title"] == "AI task from full control");
        assert!(read("tasks")["items"][0]["notes"] == "AI task notes");
        assert!(read("goals")["items"][0]["title"] == "AI goal from full control");
        assert!(read("calendar_events")["items"][0]["title"] == "AI event");
        assert!(read("journal_entries")["items"][0]["body"] == "AI body text");
        assert!(read("projects")["items"][0]["name"] == "AI project");
        assert!(read("wellness_routines")["items"][0]["name"] == "AI routine");
        assert!(read("kitchen_supplements")["items"][0]["name"] == "Magnesium");
        assert!(read("inventory_items")["items"][0]["name"] == "AI inventory item");
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn app_apply_kitchen_recipe_meal_plan_and_stock_deduction_round_trip() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let read = |resource: &str| -> Value {
            let result = execute(
                "app_read",
                &json!({"resource": resource}).to_string(),
                &workspace,
                today,
            )
            .expect("read");
            serde_json::from_str(&result.content_json).expect("read json")
        };
        let apply = |operations: Value| {
            let pending =
                plan_write("app_apply", &operations.to_string(), &workspace, today).expect("plan");
            let result = pending
                .plan
                .execute(&workspace, Utc::now(), today)
                .expect("execute");
            let value: Value = serde_json::from_str(&result.content_json).expect("result json");
            assert_eq!(value["changed"], true, "{value}");
            value
        };

        apply(json!({
            "operations": [{
                "type": "kitchen.ingredient.create",
                "arguments": {"name": "Toor dal", "stock_quantity": 500.0, "stock_unit": "g", "reorder_threshold": 0.0}
            }]
        }));
        let ingredient_id = read("kitchen_ingredients")["items"][0]["id"]
            .as_str()
            .expect("ingredient id")
            .to_owned();
        apply(json!({
            "operations": [{
                "type": "kitchen.recipe.create",
                "arguments": {
                    "name": "Dal bowl",
                    "base_servings": 1,
                    "ingredients": [{"ingredient_id": ingredient_id, "quantity": 100.0, "unit": "g"}]
                }
            }]
        }));
        let recipe_id = read("kitchen_recipes")["items"][0]["id"]
            .as_str()
            .expect("recipe id")
            .to_owned();
        apply(json!({
            "operations": [{
                "type": "kitchen.meal_slot.create",
                "arguments": {"name": "Lunch"}
            }]
        }));
        let slot_id = read("kitchen_meal_slots")["items"][0]["id"]
            .as_str()
            .expect("slot id")
            .to_owned();
        apply(json!({
            "operations": [{
                "type": "kitchen.meal_plan.set",
                "arguments": {"date": "2026-12-23", "slot_id": slot_id, "recipe_id": recipe_id, "servings": 1}
            }]
        }));
        assert_eq!(read("kitchen_meal_plan")["items"][0]["note"], "");
        apply(json!({
            "operations": [{
                "type": "kitchen.recipe.cook",
                "arguments": {"recipe_id": recipe_id, "servings": 1}
            }]
        }));
        let ingredients = read("kitchen_ingredients");
        assert_eq!(ingredients["items"][0]["stock_quantity"], 400.0);
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn ai_completing_a_project_captures_a_wrapup_and_exposes_it() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let apply = |operations: Value| {
            let pending =
                plan_write("app_apply", &operations.to_string(), &workspace, today).expect("plan");
            let result = pending
                .plan
                .execute(&workspace, Utc::now(), today)
                .expect("execute");
            let value: Value = serde_json::from_str(&result.content_json).expect("result json");
            assert_eq!(value["changed"], true, "{value}");
            value
        };
        let read = |resource: &str| -> Value {
            let result = execute(
                "app_read",
                &json!({"resource": resource}).to_string(),
                &workspace,
                today,
            )
            .expect("read");
            serde_json::from_str(&result.content_json).expect("read json")
        };
        let created = apply(json!({
            "operations": [{
                "type": "projects.create",
                "arguments": {"name": "AI wrap-up project", "status": "active"}
            }]
        }));
        let project_id = created["results"][0]["result"]["id"]
            .as_str()
            .expect("project id")
            .to_owned();
        apply(json!({
            "operations": [{
                "type": "projects.timer.start",
                "arguments": {"project_id": project_id, "note": "AI started tracking"}
            }]
        }));
        let completed = apply(json!({
            "operations": [{
                "type": "projects.set_status",
                "arguments": {"id": project_id, "status": "completed"}
            }]
        }));
        assert_eq!(completed["results"][0]["result"]["wrapup_captured"], true);
        let wrapups = read("project_wrapups");
        let wrapup = &wrapups["items"][0];
        assert_eq!(wrapup["project_name"], "AI wrap-up project");
        assert!(
            wrapup["session_count"].as_u64().unwrap_or(0) >= 1,
            "the running timer must be stopped and counted"
        );
        apply(json!({
            "operations": [{
                "type": "projects.wrapup.note",
                "arguments": {"project_id": project_id, "note": "AI closing note"}
            }]
        }));
        assert_eq!(
            read("project_wrapups")["items"][0]["note"],
            "AI closing note"
        );
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn data_export_tool_is_confirmation_gated_and_plans_the_background_export() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        assert_eq!(
            access_for("data_export"),
            Some(AiToolAccess::RequiresConfirmation)
        );
        assert!(execute("data_export", "{}", &workspace, today).is_err());
        let pending = plan_write("data_export", "{}", &workspace, today).expect("plan");
        assert!(matches!(pending.plan, WritePlan::ExportData));
        assert!(!pending.destructive);
        assert!(pending.preview.contains("full local JSON export"));
        assert!(plan_write("data_export", r#"{"unexpected":true}"#, &workspace, today).is_err());
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn app_apply_reminders_and_multi_recipe_meal_slots_round_trip() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let read = |resource: &str| -> Value {
            let result = execute(
                "app_read",
                &json!({"resource": resource}).to_string(),
                &workspace,
                today,
            )
            .expect("read");
            serde_json::from_str(&result.content_json).expect("read json")
        };
        let apply = |operations: Value| {
            let pending =
                plan_write("app_apply", &operations.to_string(), &workspace, today).expect("plan");
            let result = pending
                .plan
                .execute(&workspace, Utc::now(), today)
                .expect("execute");
            let value: Value = serde_json::from_str(&result.content_json).expect("result json");
            assert_eq!(value["changed"], true, "{value}");
            value
        };

        apply(json!({
            "operations": [{
                "type": "reminders.create",
                "arguments": {
                    "title": "Did you do yoga?",
                    "schedule": "daily",
                    "time": "07:30",
                    "target_module": "wellness"
                }
            }]
        }));
        let reminders = read("reminders");
        let reminder = &reminders["items"][0];
        assert_eq!(reminder["title"], "Did you do yoga?");
        assert_eq!(reminder["target_module"], "wellness");
        let reminder_id = reminder["id"].as_str().expect("reminder id").to_owned();
        apply(json!({
            "operations": [{
                "type": "reminders.log_completion",
                "arguments": {"id": reminder_id, "date": "2026-12-23", "note": "done"}
            }]
        }));
        let logs = read("reminder_logs");
        assert_eq!(logs["items"][0]["note"], "done");
        assert_eq!(logs["items"][0]["log_date"], "2026-12-23");

        apply(json!({
            "operations": [{
                "type": "kitchen.ingredient.create",
                "arguments": {"name": "Oats", "stock_quantity": 500.0, "stock_unit": "g"}
            }]
        }));
        let ingredient_id = read("kitchen_ingredients")["items"][0]["id"]
            .as_str()
            .expect("ingredient id")
            .to_owned();
        for name in ["Oats bowl", "Banana"] {
            apply(json!({
                "operations": [{
                    "type": "kitchen.recipe.create",
                    "arguments": {
                        "name": name,
                        "base_servings": 1,
                        "ingredients": [{"ingredient_id": ingredient_id, "quantity": 50.0, "unit": "g"}]
                    }
                }]
            }));
        }
        apply(json!({
            "operations": [{
                "type": "kitchen.meal_slot.create",
                "arguments": {"name": "Breakfast"}
            }]
        }));
        let slot_id = read("kitchen_meal_slots")["items"][0]["id"]
            .as_str()
            .expect("slot id")
            .to_owned();
        let recipes = read("kitchen_recipes");
        for recipe in recipes["items"].as_array().expect("recipes") {
            let recipe_id = recipe["id"].as_str().expect("recipe id");
            apply(json!({
                "operations": [{
                    "type": "kitchen.meal_plan.add",
                    "arguments": {"date": "2026-12-23", "slot_id": slot_id, "recipe_id": recipe_id, "servings": 1}
                }]
            }));
        }
        assert_eq!(
            read("kitchen_meal_plan")["items"]
                .as_array()
                .expect("meal plan")
                .len(),
            2
        );
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn app_apply_updates_preserve_fields_and_deletes_are_flagged() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let create = json!({
            "operations": [{
                "type": "kitchen.supplement.create",
                "arguments": {
                    "name": "Magnesium",
                    "dosage": 1.0,
                    "unit": "capsule",
                    "schedule": "Before sleep",
                    "notes": "night"
                }
            }]
        })
        .to_string();
        let pending = plan_write("app_apply", &create, &workspace, today).expect("plan create");
        pending
            .plan
            .execute(&workspace, Utc::now(), today)
            .expect("create");
        let read = |resource: &str| -> Value {
            let result = execute(
                "app_read",
                &json!({"resource": resource}).to_string(),
                &workspace,
                today,
            )
            .expect("read");
            serde_json::from_str(&result.content_json).expect("read json")
        };
        let id = read("kitchen_supplements")["items"][0]["id"]
            .as_str()
            .expect("supplement id")
            .to_owned();
        let update = json!({
            "operations": [{
                "type": "kitchen.supplement.update",
                "arguments": {"id": id, "name": "Magnesium glycinate"}
            }]
        })
        .to_string();
        let pending = plan_write("app_apply", &update, &workspace, today).expect("plan update");
        assert!(!pending.destructive);
        pending
            .plan
            .execute(&workspace, Utc::now(), today)
            .expect("update");
        let supplements = read("kitchen_supplements");
        assert_eq!(supplements["items"][0]["name"], "Magnesium glycinate");
        assert_eq!(supplements["items"][0]["schedule"], "Before sleep");
        assert_eq!(supplements["items"][0]["notes"], "night");

        let delete = json!({
            "operations": [{
                "type": "kitchen.supplement.delete",
                "arguments": {"id": id}
            }]
        })
        .to_string();
        let pending = plan_write("app_apply", &delete, &workspace, today).expect("plan delete");
        assert!(pending.destructive);
        pending
            .plan
            .execute(&workspace, Utc::now(), today)
            .expect("delete");
        assert_eq!(
            read("kitchen_supplements")["items"]
                .as_array()
                .unwrap()
                .len(),
            0
        );
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }

    #[test]
    fn tool_arguments_must_be_an_object_and_limits_are_bounded() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        assert!(execute("tasks_search", "[]", &workspace, today).is_err());
        let result = execute("tasks_search", r#"{"limit":0}"#, &workspace, today).expect("tool");
        assert!(result.content_json.contains("\"tasks\""));
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }
}
