//! Reminder and check-in actions for the AI layer.

use chrono::{DateTime, NaiveDate, NaiveTime, Timelike, Utc};
use pcc_life::{ReminderDraft, ReminderId, ReminderLogDraft, ReminderSchedule, weekday_from_label};
use serde_json::{Value, json};

use super::{AppAction, AppOp, ReadQuery, apply_string, ensure_allowed, error_text, required_id};
use crate::state::Workspace;

const REMINDER_FIELDS: &[&str] = &[
    "title",
    "notes",
    "schedule",
    "time",
    "time_minute",
    "once_date",
    "weekdays",
    "day",
    "enabled",
    "target_module",
];

/// A validated reminder operation.
#[derive(Clone, Debug)]
pub(crate) enum RemindersOp {
    Create(ReminderDraft),
    Update {
        id: ReminderId,
        draft: ReminderDraft,
    },
    Delete {
        id: ReminderId,
    },
    SetEnabled {
        id: ReminderId,
        enabled: bool,
    },
    LogCompletion {
        id: ReminderId,
        date: NaiveDate,
        note: String,
    },
    ClearCompletion {
        id: ReminderId,
        date: NaiveDate,
    },
}

/// Read reminders and completion logs.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    _today: NaiveDate,
    _query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "reminders" => workspace
            .reminders
            .reminders()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "reminder_logs" => {
            let reminders = workspace.reminders.reminders().map_err(error_text)?;
            let mut logs = Vec::new();
            for reminder in reminders {
                for log in workspace.reminders.logs(reminder.id).map_err(error_text)? {
                    logs.push(to_value(&log)?);
                }
            }
            logs
        }
        _ => {
            return Err(format!(
                "Unknown reminder resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one reminder operation.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "reminders.create" => {
            let mut draft = ReminderDraft::new();
            apply_reminder_fields(arguments, &mut draft, None)?;
            let title = draft.title.clone();
            if title.trim().is_empty() {
                return Err("A reminder needs a title.".to_owned());
            }
            AppOp {
                action: AppAction::Reminders(RemindersOp::Create(draft)),
                preview: format!("Create reminder '{}'", title.trim()),
                destructive: false,
            }
        }
        "reminders.update" => {
            let id = required_id(arguments, "id")?;
            let existing = workspace
                .reminders
                .reminder(id)
                .map_err(error_text)?
                .ok_or_else(|| "That reminder no longer exists.".to_owned())?;
            let mut draft = ReminderDraft {
                title: existing.title.clone(),
                notes: existing.notes.clone(),
                schedule: existing.schedule.clone(),
                time_minute: existing.time_minute,
                enabled: existing.enabled,
                target_module: existing.target_module.clone(),
            };
            apply_reminder_fields(arguments, &mut draft, Some(&existing.schedule))?;
            AppOp {
                action: AppAction::Reminders(RemindersOp::Update { id, draft }),
                preview: format!("Update reminder '{}'", existing.title),
                destructive: false,
            }
        }
        "reminders.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let reminder = workspace
                .reminders
                .reminder(id)
                .map_err(error_text)?
                .ok_or_else(|| "That reminder no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Reminders(RemindersOp::Delete { id }),
                preview: format!(
                    "Delete reminder '{}' and its completion history. This cannot be undone.",
                    reminder.title
                ),
                destructive: true,
            }
        }
        "reminders.set_enabled" => {
            ensure_allowed(arguments, &["id", "enabled"])?;
            let id = required_id(arguments, "id")?;
            let reminder = workspace
                .reminders
                .reminder(id)
                .map_err(error_text)?
                .ok_or_else(|| "That reminder no longer exists.".to_owned())?;
            let enabled = arguments
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or("The field 'enabled' is required and must be true or false.")?;
            AppOp {
                action: AppAction::Reminders(RemindersOp::SetEnabled { id, enabled }),
                preview: format!(
                    "{} reminder '{}'",
                    if enabled { "Enable" } else { "Disable" },
                    reminder.title
                ),
                destructive: false,
            }
        }
        "reminders.log_completion" => {
            ensure_allowed(arguments, &["id", "date", "note"])?;
            let id = required_id(arguments, "id")?;
            let reminder = workspace
                .reminders
                .reminder(id)
                .map_err(error_text)?
                .ok_or_else(|| "That reminder no longer exists.".to_owned())?;
            let date =
                super::optional_date(arguments, "date")?.ok_or("The field 'date' is required.")?;
            let note = super::optional_text(arguments, "note").unwrap_or_default();
            AppOp {
                action: AppAction::Reminders(RemindersOp::LogCompletion { id, date, note }),
                preview: format!("Log reminder '{}' done on {date}", reminder.title),
                destructive: false,
            }
        }
        "reminders.clear_completion" => {
            ensure_allowed(arguments, &["id", "date"])?;
            let id = required_id(arguments, "id")?;
            let reminder = workspace
                .reminders
                .reminder(id)
                .map_err(error_text)?
                .ok_or_else(|| "That reminder no longer exists.".to_owned())?;
            let date =
                super::optional_date(arguments, "date")?.ok_or("The field 'date' is required.")?;
            AppOp {
                action: AppAction::Reminders(RemindersOp::ClearCompletion { id, date }),
                preview: format!(
                    "Clear reminder '{}' completion on {date}. This cannot be undone.",
                    reminder.title
                ),
                destructive: true,
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved reminder operation.
pub(crate) fn execute(
    operation: RemindersOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        RemindersOp::Create(draft) => {
            let reminder = workspace
                .reminders
                .create_reminder(draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": reminder.id.to_string(), "title": reminder.title}))
        }
        RemindersOp::Update { id, draft } => {
            let reminder = workspace
                .reminders
                .update_reminder(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": reminder.id.to_string(), "title": reminder.title}))
        }
        RemindersOp::Delete { id } => {
            workspace
                .reminders
                .delete_reminder(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        RemindersOp::SetEnabled { id, enabled } => {
            let reminder = workspace
                .reminders
                .set_enabled(id, enabled, now)
                .map_err(error_text)?;
            Ok(
                json!({"status": "updated", "id": reminder.id.to_string(), "enabled": reminder.enabled}),
            )
        }
        RemindersOp::LogCompletion { id, date, note } => {
            let log = workspace
                .reminders
                .log_completion(
                    id,
                    ReminderLogDraft {
                        log_date: date,
                        note,
                    },
                    now,
                )
                .map_err(error_text)?;
            Ok(json!({
                "status": "logged",
                "id": log.id.to_string(),
                "reminder_id": log.reminder_id.to_string(),
                "log_date": log.log_date.to_string(),
            }))
        }
        RemindersOp::ClearCompletion { id, date } => {
            workspace
                .reminders
                .clear_completion(id, date)
                .map_err(error_text)?;
            Ok(
                json!({"status": "cleared", "reminder_id": id.to_string(), "date": date.to_string()}),
            )
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"reminders.create","access":"confirmation","fields":"title (required), notes, schedule (once/daily/weekly/monthly), time (HH:MM) or time_minute, once_date, weekdays (array Mon..Sun), day (monthly), enabled, target_module","description":"Create a reminder. Daily is the default; weekly needs weekdays and monthly needs day."},
            {"type":"reminders.update","access":"confirmation","fields":"id (required) plus any reminder field","description":"Update supplied reminder fields."},
            {"type":"reminders.delete","access":"destructive","fields":"id (required)","description":"Delete a reminder and its completion history."},
            {"type":"reminders.set_enabled","access":"confirmation","fields":"id (required), enabled (required boolean)","description":"Enable or disable reminders."},
            {"type":"reminders.log_completion","access":"confirmation","fields":"id (required), date (required YYYY-MM-DD), note","description":"Record a check-in completion for a date."},
            {"type":"reminders.clear_completion","access":"destructive","fields":"id (required), date (required YYYY-MM-DD)","description":"Remove one check-in completion."}
        ]
    })
}

fn apply_reminder_fields(
    arguments: &Value,
    draft: &mut ReminderDraft,
    _current_schedule: Option<&ReminderSchedule>,
) -> Result<(), String> {
    ensure_allowed(arguments, REMINDER_FIELDS)?;
    if apply_string(arguments, "title", &mut draft.title)? {
        draft.title = draft.title.trim().to_owned();
    }
    apply_string(arguments, "notes", &mut draft.notes)?;
    if let Some(value) = arguments.get("enabled") {
        draft.enabled = value
            .as_bool()
            .ok_or("The field 'enabled' must be true or false.")?;
    }
    if let Some(value) = arguments.get("target_module") {
        draft.target_module = match value {
            Value::Null => None,
            Value::String(value) => Some(value.clone()),
            _ => return Err("The field 'target_module' must be a string or null.".to_owned()),
        };
    }
    if let Some(value) = arguments.get("time") {
        let text = value
            .as_str()
            .ok_or("The field 'time' must use 24-hour HH:MM.")?;
        let time = NaiveTime::parse_from_str(text, "%H:%M")
            .map_err(|_| "The field 'time' must use 24-hour HH:MM.".to_owned())?;
        draft.time_minute = u16::try_from(time.hour() * 60 + time.minute())
            .map_err(|_| "The time is invalid.".to_owned())?;
    } else if let Some(value) = arguments.get("time_minute") {
        draft.time_minute = value
            .as_u64()
            .and_then(|value| u16::try_from(value).ok())
            .ok_or("The field 'time_minute' must be 0..1439.")?;
    }
    if let Some(value) = arguments.get("schedule") {
        let kind = value
            .as_str()
            .ok_or("The schedule must be once, daily, weekly or monthly.")?;
        draft.schedule = match kind {
            "once" => ReminderSchedule::Once {
                date: super::optional_date(arguments, "once_date")?
                    .ok_or("A one-time reminder needs once_date.")?,
            },
            "daily" => ReminderSchedule::Daily,
            "weekly" => ReminderSchedule::Weekly {
                weekdays: parse_weekdays(arguments.get("weekdays"))?,
            },
            "monthly" => ReminderSchedule::Monthly {
                day: arguments
                    .get("day")
                    .and_then(Value::as_u64)
                    .and_then(|value| u8::try_from(value).ok())
                    .ok_or("A monthly reminder needs day between 1 and 31.")?,
            },
            _ => return Err("The schedule must be once, daily, weekly or monthly.".to_owned()),
        };
    } else if draft.title.trim().is_empty() {
        return Err("A reminder needs a title.".to_owned());
    }
    Ok(())
}

fn parse_weekdays(value: Option<&Value>) -> Result<Vec<chrono::Weekday>, String> {
    let Some(value) = value else {
        return Err("A weekly reminder needs a weekdays array.".to_owned());
    };
    let items = value
        .as_array()
        .ok_or("The field 'weekdays' must be an array.")?;
    let mut weekdays = Vec::new();
    for item in items {
        let label = item.as_str().ok_or("Weekdays must be strings.")?;
        let day =
            weekday_from_label(label).ok_or("Weekdays must be Mon..Sun or Monday..Sunday.")?;
        weekdays.push(day);
    }
    if weekdays.is_empty() {
        return Err("A weekly reminder needs a weekdays array.".to_owned());
    }
    Ok(weekdays)
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value)
        .map_err(|error| format!("Could not serialize local record: {error}"))
}
