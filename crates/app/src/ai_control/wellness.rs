//! Wellness routine and completion actions for the AI layer.

use chrono::{DateTime, NaiveDate, Utc, Weekday};
use pcc_life::{Routine, RoutineDraft, RoutineId, RoutineSchedule, WellnessFilter};
use serde_json::{Value, json};

use super::{
    AppAction, AppOp, ReadQuery, apply_string, ensure_allowed, error_text, required_id,
    required_text,
};
use crate::state::Workspace;

const ROUTINE_FIELDS: &[&str] = &["name", "description", "schedule", "weekdays", "notes"];

/// A validated wellness operation.
#[derive(Clone, Debug)]
pub(crate) enum WellnessOp {
    RoutineCreate(RoutineDraft),
    RoutineUpdate {
        id: RoutineId,
        draft: RoutineDraft,
    },
    RoutineSetArchived {
        id: RoutineId,
        archived: bool,
    },
    RoutineDelete {
        id: RoutineId,
    },
    LogSet {
        routine_id: RoutineId,
        date: NaiveDate,
        completed: bool,
        note: String,
    },
}

/// Read wellness resources.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    _today: NaiveDate,
    _query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "wellness_routines" => workspace
            .wellness
            .routines(&WellnessFilter {
                include_archived: true,
                ..WellnessFilter::default()
            })
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "wellness_logs" => {
            let routines = workspace
                .wellness
                .routines(&WellnessFilter {
                    include_archived: true,
                    ..WellnessFilter::default()
                })
                .map_err(error_text)?;
            let mut logs = Vec::new();
            for routine in routines {
                for log in workspace.wellness.logs(routine.id).map_err(error_text)? {
                    logs.push(to_value(&log)?);
                }
            }
            logs
        }
        _ => {
            return Err(format!(
                "Unknown wellness resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one wellness operation.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "wellness.routine.create" => {
            ensure_allowed(arguments, ROUTINE_FIELDS)?;
            let name = required_text(arguments, "name")?;
            let mut draft = RoutineDraft::new();
            draft.name = name.clone();
            apply_routine_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Wellness(WellnessOp::RoutineCreate(draft)),
                preview: format!("Create wellness routine '{name}'"),
                destructive: false,
            }
        }
        "wellness.routine.update" => {
            ensure_allowed(arguments, ROUTINE_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let routine = loader(workspace, id)?;
            let mut draft = routine_draft_from(&routine);
            let fields = apply_routine_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Wellness(WellnessOp::RoutineUpdate { id, draft }),
                preview: format!(
                    "Update routine '{}'{}",
                    routine.name,
                    field_summary(&fields)
                ),
                destructive: false,
            }
        }
        "wellness.routine.set_archived" => {
            ensure_allowed(arguments, &["id", "archived"])?;
            let id = required_id(arguments, "id")?;
            let routine = loader(workspace, id)?;
            let archived = arguments
                .get("archived")
                .and_then(Value::as_bool)
                .ok_or_else(|| {
                    "The field 'archived' is required and must be true or false.".to_owned()
                })?;
            AppOp {
                action: AppAction::Wellness(WellnessOp::RoutineSetArchived { id, archived }),
                preview: if archived {
                    format!("Archive routine '{}'", routine.name)
                } else {
                    format!("Restore routine '{}'", routine.name)
                },
                destructive: false,
            }
        }
        "wellness.routine.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let routine = loader(workspace, id)?;
            AppOp {
                action: AppAction::Wellness(WellnessOp::RoutineDelete { id }),
                preview: format!(
                    "Delete wellness routine '{}' and its completion history. This cannot be undone.",
                    routine.name
                ),
                destructive: true,
            }
        }
        "wellness.log.set" => {
            ensure_allowed(arguments, &["routine_id", "date", "completed", "note"])?;
            let routine_id = required_id(arguments, "routine_id")?;
            let routine = loader(workspace, routine_id)?;
            let date = super::optional_date(arguments, "date")?
                .ok_or_else(|| "The field 'date' is required.".to_owned())?;
            let completed = arguments
                .get("completed")
                .and_then(Value::as_bool)
                .ok_or_else(|| {
                    "The field 'completed' is required and must be true or false.".to_owned()
                })?;
            let note = super::optional_text(arguments, "note").unwrap_or_default();
            AppOp {
                action: AppAction::Wellness(WellnessOp::LogSet {
                    routine_id,
                    date,
                    completed,
                    note,
                }),
                preview: if completed {
                    format!("Mark routine '{}' complete on {date}", routine.name)
                } else {
                    format!(
                        "Clear the completion of routine '{}' on {date}. This cannot be undone.",
                        routine.name
                    )
                },
                destructive: !completed,
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved wellness operation.
pub(crate) fn execute(
    operation: WellnessOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        WellnessOp::RoutineCreate(draft) => {
            let routine = workspace
                .wellness
                .create_routine(draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": routine.id.to_string(), "name": routine.name}))
        }
        WellnessOp::RoutineUpdate { id, draft } => {
            let routine = workspace
                .wellness
                .update_routine(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": routine.id.to_string(), "name": routine.name}))
        }
        WellnessOp::RoutineSetArchived { id, archived } => {
            let routine = workspace
                .wellness
                .set_archived(id, archived, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "id": routine.id.to_string(),
                "archived": routine.archived,
            }))
        }
        WellnessOp::RoutineDelete { id } => {
            workspace.wellness.delete_routine(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        WellnessOp::LogSet {
            routine_id,
            date,
            completed,
            note,
        } => {
            workspace
                .wellness
                .set_completed(routine_id, date, completed, &note, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": if completed { "completed" } else { "cleared" },
                "routine_id": routine_id.to_string(),
                "date": date.to_string(),
            }))
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"wellness.routine.create","access":"confirmation","fields":"name (required), description, schedule (daily/weekly), weekdays (array of Mon..Sun or Monday..Sunday), notes","description":"Create a wellness routine."},
            {"type":"wellness.routine.update","access":"confirmation","fields":"id (required) plus any routine field","description":"Update only supplied routine fields."},
            {"type":"wellness.routine.set_archived","access":"confirmation","fields":"id (required), archived (required boolean)","description":"Archive or restore a routine."},
            {"type":"wellness.routine.delete","access":"destructive","fields":"id (required)","description":"Delete a routine and its completion history."},
            {"type":"wellness.log.set","access":"confirmation","fields":"routine_id (required), date (required YYYY-MM-DD), completed (required boolean), note","description":"Record or clear a routine's completion for a date. Notes are preserved when an empty note updates an existing completion."}
        ]
    })
}

fn loader(workspace: &Workspace, id: RoutineId) -> Result<Routine, String> {
    workspace
        .wellness
        .routine(id)
        .map_err(error_text)?
        .ok_or_else(|| "That routine no longer exists.".to_owned())
}

fn apply_routine_fields(
    arguments: &Value,
    draft: &mut RoutineDraft,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "name", &mut draft.name)? {
        fields.push("name".to_owned());
    }
    if apply_string(arguments, "description", &mut draft.description)? {
        fields.push("description".to_owned());
    }
    if let Some(value) = arguments.get("schedule") {
        let text = value
            .as_str()
            .ok_or_else(|| "The field 'schedule' must be a string.".to_owned())?;
        draft.schedule = RoutineSchedule::from_storage(text)
            .ok_or_else(|| "Schedule must be daily or weekly.".to_owned())?;
        fields.push("schedule".to_owned());
    }
    if let Some(value) = arguments.get("weekdays") {
        draft.weekdays = parse_weekdays(value)?;
        fields.push("weekdays".to_owned());
    }
    if apply_string(arguments, "notes", &mut draft.notes)? {
        fields.push("notes".to_owned());
    }
    Ok(fields)
}

fn parse_weekdays(value: &Value) -> Result<Vec<Weekday>, String> {
    let values = value
        .as_array()
        .ok_or_else(|| "The field 'weekdays' must be an array of weekday names.".to_owned())?;
    let mut days = Vec::with_capacity(values.len());
    for value in values {
        let text = value
            .as_str()
            .ok_or_else(|| "Weekday values must be strings.".to_owned())?;
        let day = match text.to_ascii_lowercase().as_str() {
            "mon" | "monday" => Weekday::Mon,
            "tue" | "tues" | "tuesday" => Weekday::Tue,
            "wed" | "wednesday" => Weekday::Wed,
            "thu" | "thur" | "thurs" | "thursday" => Weekday::Thu,
            "fri" | "friday" => Weekday::Fri,
            "sat" | "saturday" => Weekday::Sat,
            "sun" | "sunday" => Weekday::Sun,
            _ => return Err("Weekday must be Mon..Sun or Monday..Sunday.".to_owned()),
        };
        days.push(day);
    }
    Ok(days)
}

fn routine_draft_from(routine: &Routine) -> RoutineDraft {
    RoutineDraft {
        name: routine.name.clone(),
        description: routine.description.clone(),
        schedule: routine.schedule,
        weekdays: routine.weekdays.clone(),
        notes: routine.notes.clone(),
    }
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
