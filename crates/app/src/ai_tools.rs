//! Read-only application tools exposed to the optional AI chat.
//!
//! Tool implementations call public domain services, never SQLite, and return
//! only the fields needed for the request. Writes and destructive tools are
//! deliberately absent from this build.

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
}

/// Look up the safety class of a tool.
pub(crate) fn access_for(name: &str) -> Option<AiToolAccess> {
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
    })
}

/// Execute one read-only tool call.
pub(crate) fn execute(
    name: &str,
    arguments_json: &str,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<AiToolResult, String> {
    let arguments = parse_arguments(name, arguments_json)?;
    let content = match name {
        "tasks_search" => tasks_search(&arguments, workspace, today)?,
        "goals_list" => goals_list(&arguments, workspace)?,
        "calendar_upcoming" => calendar_upcoming(&arguments, workspace, today)?,
        "projects_list" => projects_list(&arguments, workspace)?,
        "journal_recent" => journal_recent(&arguments, workspace, today)?,
        "inventory_low_stock" => inventory_low_stock(&arguments, workspace)?,
        "tasks_create" | "tasks_update" | "tasks_complete" => {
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
    fn tool_arguments_must_be_an_object_and_limits_are_bounded() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        assert!(execute("tasks_search", "[]", &workspace, today).is_err());
        let result = execute("tasks_search", r#"{"limit":0}"#, &workspace, today).expect("tool");
        assert!(result.content_json.contains("\"tasks\""));
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }
}
