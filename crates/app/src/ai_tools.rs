//! Read-only application tools exposed to the optional AI chat.
//!
//! Tool implementations call public domain services, never SQLite, and return
//! only the fields needed for the request. Writes and destructive tools are
//! deliberately absent from this build.

use chrono::{Duration, NaiveDate};
use pcc_integrations::{AiToolAccess, AiToolDescriptor, AiToolResult};
use pcc_life::{GoalFilter, GoalStatusFilter, InventoryFilter, ProjectFilter, ProjectStatus};
use pcc_tasks::{DueFilter, TaskFilter, TaskStatusFilter};
use serde_json::{Value, json};

use crate::state::Workspace;

const TASKS_SEARCH_SCHEMA: &str = r#"{"type":"object","properties":{"query":{"type":"string","description":"Text to match against task titles and notes. Omit or use a short phrase."},"status":{"type":"string","enum":["open","completed","all"],"description":"Defaults to open."},"limit":{"type":"integer","minimum":1,"maximum":25,"description":"Defaults to 10."}},"additionalProperties":false}"#;
const GOALS_LIST_SCHEMA: &str = r#"{"type":"object","properties":{"status":{"type":"string","enum":["active","completed","archived","all"],"description":"Defaults to active."},"limit":{"type":"integer","minimum":1,"maximum":20,"description":"Defaults to 10."}},"additionalProperties":false}"#;
const CALENDAR_SCHEMA: &str = r#"{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":31,"description":"Look-ahead window in local days; defaults to 7."},"limit":{"type":"integer","minimum":1,"maximum":30,"description":"Defaults to 15."}},"additionalProperties":false}"#;
const PROJECTS_SCHEMA: &str = r#"{"type":"object","properties":{"status":{"type":"string","enum":["active","paused","completed","archived","all"],"description":"Defaults to all."},"limit":{"type":"integer","minimum":1,"maximum":20,"description":"Defaults to 10."}},"additionalProperties":false}"#;
const JOURNAL_SCHEMA: &str = r#"{"type":"object","properties":{"days":{"type":"integer","minimum":1,"maximum":90,"description":"Look-back window in local days; defaults to 14."},"limit":{"type":"integer","minimum":1,"maximum":10,"description":"Defaults to 5."}},"additionalProperties":false}"#;
const INVENTORY_SCHEMA: &str = r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":25,"description":"Defaults to 10."}},"additionalProperties":false}"#;

/// Tool metadata sent to an explicit chat request.
pub(crate) fn descriptors() -> Vec<AiToolDescriptor> {
    vec![
        AiToolDescriptor {
            name: "tasks.search",
            description: "Read matching task titles, completion state, due date, priority, list and tags. No notes or subtasks.",
            parameters_json: TASKS_SEARCH_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "goals.list",
            description: "Read goal titles, horizon, status, target date and milestone/task progress.",
            parameters_json: GOALS_LIST_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "calendar.upcoming",
            description: "Read upcoming local events in a short look-ahead window, with date, times and location.",
            parameters_json: CALENDAR_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "projects.list",
            description: "Read project names, status, target date and milestone counts.",
            parameters_json: PROJECTS_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "journal.recent",
            description: "Read recent journal entry titles, dates and tags. Entry bodies are not exposed.",
            parameters_json: JOURNAL_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: "inventory.low_stock",
            description: "Read low-stock inventory item names, quantities, units and locations.",
            parameters_json: INVENTORY_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
    ]
}

/// Execute one read-only tool call.
pub(crate) fn execute(
    name: &str,
    arguments_json: &str,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<AiToolResult, String> {
    let arguments: Value = if arguments_json.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(arguments_json)
            .map_err(|error| format!("Invalid JSON arguments for {name}: {error}"))?
    };
    if !arguments.is_object() {
        return Err(format!("Arguments for {name} must be a JSON object."));
    }
    let content = match name {
        "tasks.search" => tasks_search(&arguments, workspace, today)?,
        "goals.list" => goals_list(&arguments, workspace)?,
        "calendar.upcoming" => calendar_upcoming(&arguments, workspace, today)?,
        "projects.list" => projects_list(&arguments, workspace)?,
        "journal.recent" => journal_recent(&arguments, workspace, today)?,
        "inventory.low_stock" => inventory_low_stock(&arguments, workspace)?,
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

    fn workspace() -> (Workspace, AppPaths) {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("ai-tools-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::from_roots(root.join("config"), root.join("data"));
        let workspace = Workspace::open(&paths).expect("workspace");
        (workspace, paths)
    }

    #[test]
    fn every_registered_tool_is_read_only_with_valid_json_schema() {
        let tools = descriptors();
        assert!(!tools.is_empty());
        for tool in tools {
            assert_eq!(tool.access, AiToolAccess::ReadOnly, "{}", tool.name);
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
            "tasks.search",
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
    fn tool_arguments_must_be_an_object_and_limits_are_bounded() {
        let (workspace, paths) = workspace();
        let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        assert!(execute("tasks.search", "[]", &workspace, today).is_err());
        let result = execute("tasks.search", r#"{"limit":0}"#, &workspace, today).expect("tool");
        assert!(result.content_json.contains("\"tasks\""));
        let _ = fs::remove_dir_all(paths.data_dir().parent().unwrap());
    }
}
