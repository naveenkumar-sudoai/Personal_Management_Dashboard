//! Full-app AI control surface.
//!
//! The assistant reads through `app_read`, discovers exact operation names and
//! fields through `app_catalog`, and proposes writes through `app_apply`. Every
//! write is validated against the same domain services used by the native UI
//! and is shown for explicit approval before execution.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_integrations::{AiToolAccess, AiToolCall, AiToolDescriptor, AiToolResult};
use serde_json::{Value, json};

use crate::ai_tools::{PendingAiWrite, WritePlan};
use crate::state::Workspace;

mod calendar;
mod goals;
mod inventory;
mod journal;
mod kitchen;
mod projects;
mod reminders;
mod tasks;
mod wellness;

const APP_CATALOG: &str = "app_catalog";
const APP_READ: &str = "app_read";
const APP_APPLY: &str = "app_apply";
/// Dedicated tool for starting a full local data export.
pub(crate) const DATA_EXPORT: &str = "data_export";

const APP_CATALOG_SCHEMA: &str =
    r#"{"type":"object","properties":{},"additionalProperties":false}"#;
const APP_READ_SCHEMA: &str = r#"{"type":"object","properties":{"resource":{"type":"string","description":"Resource name from app_catalog, for example kitchen_supplements."},"id":{"type":"string","description":"Optional exact record id."},"query":{"type":"string","description":"Optional case-insensitive text filter."},"from":{"type":"string","description":"Optional local start date YYYY-MM-DD for date-ranged resources."},"to":{"type":"string","description":"Optional local end date YYYY-MM-DD."},"limit":{"type":"integer","minimum":1,"maximum":200,"description":"Defaults to 50."}},"required":["resource"],"additionalProperties":false}"#;
const APP_APPLY_SCHEMA: &str = r#"{"type":"object","properties":{"operations":{"type":"array","minItems":1,"maxItems":20,"items":{"type":"object","properties":{"type":{"type":"string","description":"Operation type from app_catalog, for example kitchen.supplement.create."},"arguments":{"type":"object","description":"Fields for this operation; see app_catalog.","additionalProperties":true}},"required":["type","arguments"],"additionalProperties":false}}},"required":["operations"],"additionalProperties":false}"#;
const APP_CATALOG_INSTRUCTIONS: &str = "Call app_catalog once before multi-step work to learn exact resource names, operation types and fields. Use app_read to inspect current records. Use app_apply with one or more operations to create, update, log or delete records. For updates, send only the fields you want to change; the app preserves the rest. Use ids returned by app_read. Dates are local YYYY-MM-DD. Every write or delete is previewed and requires user approval; never claim success until the tool result confirms it. The existing task tools are shortcuts, but app_apply can also manage tasks and every other data module. Use the separate data_export tool to start a full local JSON export; it runs in the background.";

/// One validated operation waiting in an approved batch.
#[derive(Clone, Debug)]
pub(crate) struct AppOp {
    /// Domain operation.
    pub(crate) action: AppAction,
    /// Human-readable confirmation line.
    pub(crate) preview: String,
    /// Whether this operation deletes user data.
    pub(crate) destructive: bool,
}

/// All supported app operations.
#[derive(Clone, Debug)]
pub(crate) enum AppAction {
    /// Kitchen, meal-plan, supplement and shopping operations.
    Kitchen(kitchen::KitchenOp),
    /// Task, list, category, tag and saved-view operations.
    Tasks(tasks::TaskOp),
    /// Goal and milestone operations.
    Goals(goals::GoalOp),
    /// Calendar event operations.
    Calendar(calendar::CalendarOp),
    /// Journal entry operations.
    Journal(journal::JournalOp),
    /// Project, milestone, timer and session operations.
    Projects(projects::ProjectOp),
    /// Wellness routine and completion operations.
    Wellness(wellness::WellnessOp),
    /// Inventory and maintenance operations.
    Inventory(inventory::InventoryOp),
    /// Reminder and check-in operations.
    Reminders(reminders::RemindersOp),
}

/// Read request shared by all resources.
#[derive(Clone, Debug)]
pub(crate) struct ReadQuery {
    pub(crate) id: Option<String>,
    pub(crate) query: String,
    pub(crate) from: Option<NaiveDate>,
    pub(crate) to: Option<NaiveDate>,
    pub(crate) limit: usize,
}

/// Tool metadata for the full-app control surface.
pub(crate) fn descriptors() -> Vec<AiToolDescriptor> {
    vec![
        AiToolDescriptor {
            name: APP_CATALOG,
            description: APP_CATALOG_INSTRUCTIONS,
            parameters_json: APP_CATALOG_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: APP_READ,
            description: "Read local Personal Command Center records. Use app_catalog for valid resource names. Results include ids and mutable fields; journal entries include their body. Limit and query are optional.",
            parameters_json: APP_READ_SCHEMA,
            access: AiToolAccess::ReadOnly,
        },
        AiToolDescriptor {
            name: APP_APPLY,
            description: "Propose one or more local app operations: create, update, log or delete. Every operation is shown as a confirmation preview and requires user approval before it runs. Deletions are destructive and include a warning. Use app_catalog for exact operation types and fields.",
            parameters_json: APP_APPLY_SCHEMA,
            access: AiToolAccess::RequiresConfirmation,
        },
        AiToolDescriptor {
            name: DATA_EXPORT,
            description: "Start a full local JSON data export of every record, reminder log, sanitized setting and attachments manifest. The export runs in the background and excludes API keys. Requires explicit user approval; the result confirms that the background export started.",
            parameters_json: r#"{"type":"object","properties":{},"additionalProperties":false}"#,
            access: AiToolAccess::RequiresConfirmation,
        },
    ]
}

/// Safety class by tool name.
pub(crate) fn access_for(name: &str) -> Option<AiToolAccess> {
    descriptors()
        .into_iter()
        .find(|tool| tool.name == name)
        .map(|tool| tool.access)
}

/// Run a read-only app tool.
pub(crate) fn execute(
    name: &str,
    arguments_json: &str,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<AiToolResult, String> {
    let arguments = parse_arguments(name, arguments_json)?;
    match name {
        APP_CATALOG => Ok(AiToolResult {
            content_json: catalog().to_string(),
        }),
        APP_READ => {
            let resource = required_text(&arguments, "resource")?;
            let query = read_query(&arguments)?;
            let items = read_resource(&resource, workspace, today, &query)?;
            let content = json!({
                "resource": resource,
                "count": items.len(),
                "items": items,
            });
            Ok(AiToolResult {
                content_json: content.to_string(),
            })
        }
        APP_APPLY => Err("The tool app_apply requires explicit user confirmation.".to_owned()),
        _ => Err(format!("The AI requested an unknown app tool: {name}")),
    }
}

/// Plan one app_apply call. No database write happens here.
pub(crate) fn plan_apply(
    arguments_json: &str,
    workspace: &Workspace,
    today: NaiveDate,
) -> Result<PendingAiWrite, String> {
    let arguments = parse_arguments(APP_APPLY, arguments_json)?;
    let operations = arguments
        .get("operations")
        .and_then(Value::as_array)
        .ok_or_else(|| "operations must be an array.".to_owned())?;
    if operations.is_empty() {
        return Err("Provide at least one operation.".to_owned());
    }
    if operations.len() > 20 {
        return Err("Propose at most 20 operations at once.".to_owned());
    }

    let mut app_ops = Vec::with_capacity(operations.len());
    for operation in operations {
        let kind = operation
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| "Each operation needs a string type.".to_owned())?;
        let args = operation
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return Err(format!("Arguments for {kind} must be a JSON object."));
        }
        let planned = match kitchen::plan(kind, &args, workspace, today)? {
            Some(operation) => Some(operation),
            None => match tasks::plan(kind, &args, workspace, today)? {
                Some(operation) => Some(operation),
                None => match goals::plan(kind, &args, workspace, today)? {
                    Some(operation) => Some(operation),
                    None => match calendar::plan(kind, &args, workspace, today)? {
                        Some(operation) => Some(operation),
                        None => match journal::plan(kind, &args, workspace, today)? {
                            Some(operation) => Some(operation),
                            None => match projects::plan(kind, &args, workspace, today)? {
                                Some(operation) => Some(operation),
                                None => match wellness::plan(kind, &args, workspace, today)? {
                                    Some(operation) => Some(operation),
                                    None => match inventory::plan(kind, &args, workspace, today)? {
                                        Some(operation) => Some(operation),
                                        None => reminders::plan(kind, &args, workspace, today)?,
                                    },
                                },
                            },
                        },
                    },
                },
            },
        }
        .ok_or_else(|| format!("Unknown operation type '{kind}'. Call app_catalog."))?;
        app_ops.push(planned);
    }

    let destructive = app_ops.iter().any(|operation| operation.destructive);
    let preview = app_ops
        .iter()
        .enumerate()
        .map(|(index, operation)| format!("{}. {}", index + 1, operation.preview))
        .collect::<Vec<_>>()
        .join("\n");
    let call = AiToolCall {
        id: String::new(),
        name: APP_APPLY.to_owned(),
        arguments_json: arguments_json.to_owned(),
    };
    Ok(PendingAiWrite {
        call,
        preview,
        destructive,
        plan: WritePlan::AppBatch(app_ops),
    })
}

/// Execute an approved app batch.
pub(crate) fn execute_batch(
    operations: Vec<AppOp>,
    workspace: &Workspace,
    today: NaiveDate,
) -> Value {
    let now = chrono::Utc::now();
    let mut results = Vec::with_capacity(operations.len());
    let mut changed = false;
    for operation in operations {
        let preview = operation.preview.clone();
        match execute_op(operation.action, workspace, now, today) {
            Ok(value) => {
                changed = true;
                results.push(json!({
                    "preview": preview,
                    "status": "applied",
                    "result": value,
                }));
            }
            Err(error) => {
                results.push(json!({
                    "preview": preview,
                    "status": "error",
                    "error": error,
                }));
            }
        }
    }
    json!({
        "changed": changed,
        "results": results,
    })
}

fn execute_op(
    action: AppAction,
    workspace: &Workspace,
    now: chrono::DateTime<chrono::Utc>,
    today: NaiveDate,
) -> Result<Value, String> {
    match action {
        AppAction::Kitchen(operation) => kitchen::execute(operation, workspace, now, today),
        AppAction::Tasks(operation) => tasks::execute(operation, workspace, now, today),
        AppAction::Goals(operation) => goals::execute(operation, workspace, now, today),
        AppAction::Calendar(operation) => calendar::execute(operation, workspace, now, today),
        AppAction::Journal(operation) => journal::execute(operation, workspace, now, today),
        AppAction::Projects(operation) => projects::execute(operation, workspace, now, today),
        AppAction::Wellness(operation) => wellness::execute(operation, workspace, now, today),
        AppAction::Inventory(operation) => inventory::execute(operation, workspace, now, today),
        AppAction::Reminders(operation) => reminders::execute(operation, workspace, now, today),
    }
}

/// Full catalog returned by `app_catalog`.
pub(crate) fn catalog() -> Value {
    let mut resources = vec![
        json!({
            "name": "kitchen_ingredients",
            "description": "Pantry ingredients with stock, threshold, location, expiry and notes.",
        }),
        json!({
            "name": "kitchen_recipes",
            "description": "Recipes with ingredient lines, servings, times and notes.",
        }),
        json!({
            "name": "kitchen_meal_slots",
            "description": "Meal-plan slots in display order.",
        }),
        json!({
            "name": "kitchen_meal_plan",
            "description": "Meal-plan entries. Optional from/to local dates default to today through 14 days ahead.",
        }),
        json!({
            "name": "kitchen_supplements",
            "description": "Supplement stack with dosage, unit, schedule, notes and active state.",
        }),
        json!({
            "name": "kitchen_supplement_intakes",
            "description": "Recorded supplement intake history.",
        }),
        json!({
            "name": "kitchen_shopping",
            "description": "Shopping list with checked state and optional ingredient links.",
        }),
    ];
    let mut operations = vec![];
    let kitchen_catalog = kitchen::catalog();
    if let Some(items) = kitchen_catalog.get("resources").and_then(Value::as_array) {
        resources.extend(items.iter().cloned());
    }
    if let Some(items) = kitchen_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    let task_catalog = tasks::catalog();
    if let Some(items) = task_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    let goal_catalog = goals::catalog();
    if let Some(items) = goal_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    let calendar_catalog = calendar::catalog();
    if let Some(items) = calendar_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    let journal_catalog = journal::catalog();
    if let Some(items) = journal_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    let project_catalog = projects::catalog();
    if let Some(items) = project_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    let wellness_catalog = wellness::catalog();
    if let Some(items) = wellness_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    let inventory_catalog = inventory::catalog();
    if let Some(items) = inventory_catalog
        .get("operations")
        .and_then(Value::as_array)
    {
        operations.extend(items.iter().cloned());
    }
    let reminder_catalog = reminders::catalog();
    if let Some(items) = reminder_catalog.get("operations").and_then(Value::as_array) {
        operations.extend(items.iter().cloned());
    }
    resources.extend([
        json!({"name": "tasks", "description": "All tasks, including notes, tags, subtasks and completion state."}),
        json!({"name": "task_lists", "description": "Task lists with ids, names, colors and default flag."}),
        json!({"name": "task_categories", "description": "Task categories with ids and names."}),
        json!({"name": "task_tags", "description": "All shared task/journal tags."}),
        json!({"name": "task_saved_views", "description": "Saved task views and their filters."}),
        json!({"name": "task_counts", "description": "Open/due/overdue/completed counters."}),
        json!({"name": "goals", "description": "Goals with milestones and completion state."}),
        json!({"name": "goal_progress", "description": "Weighted milestone/task progress for every goal."}),
        json!({"name": "calendar_events", "description": "Base calendar events, including recurrence rules."}),
        json!({"name": "calendar_occurrences", "description": "Expanded occurrences in a date range; optional from/to default to today plus 14 days."}),
        json!({"name": "journal_entries", "description": "Journal entries with their full Markdown bodies; optional from/to filter."}),
        json!({"name": "projects", "description": "Projects with milestones and status."}),
        json!({"name": "project_sessions", "description": "All project work sessions."}),
        json!({"name": "project_timer", "description": "The single running or paused project timer, if one exists."}),
        json!({"name": "project_links", "description": "Each project's linked task ids."}),
        json!({"name": "project_wrapups", "description": "Frozen project completion snapshots with tracked-time, session, milestone and task statistics."}),
        json!({"name": "wellness_routines", "description": "Wellness routines, schedules, weekdays and archive state."}),
        json!({"name": "wellness_logs", "description": "All wellness completion logs."}),
        json!({"name": "inventory_items", "description": "Inventory items with quantities, locations, purchase and maintenance fields."}),
        json!({"name": "inventory_maintenance", "description": "All inventory maintenance records."}),
        json!({"name": "reminders", "description": "Recurring reminders, schedules, targets and last-notified dates."}),
        json!({"name": "reminder_logs", "description": "All reminder completion logs."}),
    ]);
    json!({
        "instructions": APP_CATALOG_INSTRUCTIONS,
        "resources": resources,
        "operations": operations,
    })
}

fn read_resource(
    resource: &str,
    workspace: &Workspace,
    today: NaiveDate,
    query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let mut items = if resource.starts_with("kitchen_") {
        kitchen::read(resource, workspace, today, query)?
    } else if resource == "tasks"
        || resource == "task_lists"
        || resource == "task_categories"
        || resource == "task_tags"
        || resource == "task_saved_views"
        || resource == "task_counts"
    {
        tasks::read(resource, workspace, today, query)?
    } else if resource == "goals" || resource == "goal_progress" {
        goals::read(resource, workspace, today, query)?
    } else if resource == "calendar_events" || resource == "calendar_occurrences" {
        calendar::read(resource, workspace, today, query)?
    } else if resource == "journal_entries" {
        journal::read(resource, workspace, today, query)?
    } else if resource == "projects"
        || resource == "project_sessions"
        || resource == "project_timer"
        || resource == "project_links"
        || resource == "project_wrapups"
    {
        projects::read(resource, workspace, today, query)?
    } else if resource == "wellness_routines" || resource == "wellness_logs" {
        wellness::read(resource, workspace, today, query)?
    } else if resource == "inventory_items" || resource == "inventory_maintenance" {
        inventory::read(resource, workspace, today, query)?
    } else if resource == "reminders" || resource == "reminder_logs" {
        reminders::read(resource, workspace, today, query)?
    } else {
        return Err(format!(
            "Unknown resource '{resource}'. Call app_catalog for valid resource names."
        ));
    };
    if let Some(id) = &query.id {
        items.retain(|item| item.get("id").and_then(Value::as_str) == Some(id.as_str()));
    }
    if !query.query.trim().is_empty() {
        let needle = query.query.to_lowercase();
        items.retain(|item| item.to_string().to_lowercase().contains(&needle));
    }
    items.truncate(query.limit);
    Ok(items)
}

fn read_query(arguments: &Value) -> Result<ReadQuery, String> {
    let id = arguments
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let query = arguments
        .get("query")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let from = optional_date(arguments, "from")?.or(optional_date(arguments, "from_date")?);
    let to = optional_date(arguments, "to")?.or(optional_date(arguments, "to_date")?);
    let limit = match arguments.get("limit") {
        None | Some(Value::Null) => 50,
        Some(value) => value
            .as_u64()
            .map(|value| value.clamp(1, 200) as usize)
            .ok_or_else(|| "The limit must be between 1 and 200.".to_owned())?,
    };
    Ok(ReadQuery {
        id,
        query,
        from,
        to,
        limit,
    })
}

fn parse_arguments(name: &str, arguments_json: &str) -> Result<Value, String> {
    let arguments: Value = serde_json::from_str(arguments_json)
        .map_err(|_| format!("The arguments for {name} must be valid JSON."))?;
    if !arguments.is_object() {
        return Err(format!("The arguments for {name} must be a JSON object."));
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
        .ok_or_else(|| format!("The field '{name}' is required and must be a non-empty string."))
}

fn required_id<T: std::str::FromStr>(arguments: &Value, name: &str) -> Result<T, String> {
    let value = required_text(arguments, name)?;
    value
        .parse()
        .map_err(|_| format!("The field '{name}' is not a valid id."))
}

fn optional_text(arguments: &Value, name: &str) -> Option<String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn optional_datetime(arguments: &Value, name: &str) -> Result<Option<DateTime<Utc>>, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => DateTime::parse_from_rfc3339(value)
            .map(|value| Some(value.with_timezone(&Utc)))
            .map_err(|_| {
                format!("The field '{name}' must be an RFC3339 timestamp with a timezone.")
            }),
        _ => Err(format!(
            "The field '{name}' must be an RFC3339 timestamp string or null."
        )),
    }
}

fn optional_date(arguments: &Value, name: &str) -> Result<Option<NaiveDate>, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => NaiveDate::parse_from_str(value, "%Y-%m-%d")
            .map(Some)
            .map_err(|_| format!("The field '{name}' must be a local date in YYYY-MM-DD format.")),
        _ => Err(format!("The field '{name}' must be a date string or null.")),
    }
}

fn required_f64(arguments: &Value, name: &str) -> Result<f64, String> {
    arguments
        .get(name)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("The field '{name}' is required and must be a number."))
}

fn required_u32(arguments: &Value, name: &str) -> Result<u32, String> {
    arguments
        .get(name)
        .and_then(Value::as_u64)
        .and_then(|value| u32::try_from(value).ok())
        .ok_or_else(|| {
            format!("The field '{name}' is required and must be a non-negative integer.")
        })
}

fn optional_u32(arguments: &Value, name: &str) -> Result<Option<u32>, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(value)) => value
            .as_u64()
            .and_then(|value| u32::try_from(value).ok())
            .map(Some)
            .ok_or_else(|| format!("The field '{name}' must be a non-negative integer.")),
        _ => Err(format!(
            "The field '{name}' must be a non-negative integer."
        )),
    }
}

fn ensure_allowed(arguments: &Value, allowed: &[&str]) -> Result<(), String> {
    let object = arguments
        .as_object()
        .ok_or_else(|| "Arguments must be a JSON object.".to_owned())?;
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) && key != "id" {
            return Err(format!(
                "Unknown field '{key}'. Allowed fields: {}.",
                allowed.join(", ")
            ));
        }
    }
    Ok(())
}

fn apply_string(arguments: &Value, name: &str, target: &mut String) -> Result<bool, String> {
    match arguments.get(name) {
        None => Ok(false),
        Some(Value::String(value)) => {
            *target = value.clone();
            Ok(true)
        }
        Some(Value::Null) => {
            target.clear();
            Ok(true)
        }
        _ => Err(format!("The field '{name}' must be a string.")),
    }
}

fn apply_optional_date(
    arguments: &Value,
    name: &str,
    target: &mut Option<NaiveDate>,
) -> Result<bool, String> {
    match arguments.get(name) {
        None => Ok(false),
        Some(value) => {
            *target = if value.is_null() {
                None
            } else {
                Some(
                    NaiveDate::parse_from_str(
                        value.as_str().ok_or_else(|| {
                            format!("The field '{name}' must be a local date in YYYY-MM-DD format.")
                        })?,
                        "%Y-%m-%d",
                    )
                    .map_err(|_| {
                        format!("The field '{name}' must be a local date in YYYY-MM-DD format.")
                    })?,
                )
            };
            Ok(true)
        }
    }
}

fn apply_f64(arguments: &Value, name: &str, target: &mut f64) -> Result<bool, String> {
    match arguments.get(name) {
        None => Ok(false),
        Some(value) => {
            *target = value
                .as_f64()
                .ok_or_else(|| format!("The field '{name}' must be a number."))?;
            Ok(true)
        }
    }
}

fn apply_u32(arguments: &Value, name: &str, target: &mut u32) -> Result<bool, String> {
    match arguments.get(name) {
        None => Ok(false),
        Some(value) => {
            *target = value
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .ok_or_else(|| format!("The field '{name}' must be a non-negative integer."))?;
            Ok(true)
        }
    }
}

fn apply_bool(arguments: &Value, name: &str, target: &mut bool) -> Result<bool, String> {
    match arguments.get(name) {
        None => Ok(false),
        Some(value) => {
            *target = value
                .as_bool()
                .ok_or_else(|| format!("The field '{name}' must be true or false."))?;
            Ok(true)
        }
    }
}

fn error_text(error: pcc_core::PccError) -> String {
    error.to_string()
}
