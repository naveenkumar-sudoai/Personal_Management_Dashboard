//! Calendar event actions for the AI layer.

use chrono::{DateTime, Duration, NaiveDate, Utc};
use pcc_life::{CalendarEvent, CalendarEventDraft, CalendarEventId, CalendarRecurrence};
use serde_json::{Value, json};

use super::{
    AppAction, AppOp, ReadQuery, apply_optional_date, apply_string, ensure_allowed, error_text,
    required_id, required_text,
};
use crate::state::Workspace;

const EVENT_FIELDS: &[&str] = &[
    "title",
    "notes",
    "location",
    "event_date",
    "start_minute",
    "end_minute",
    "recurrence",
    "recurrence_end_date",
    "reminder_minutes_before",
];

/// A validated calendar operation.
#[derive(Clone, Debug)]
pub(crate) enum CalendarOp {
    Create(CalendarEventDraft),
    Update {
        id: CalendarEventId,
        draft: CalendarEventDraft,
    },
    Delete {
        id: CalendarEventId,
    },
}

/// Read calendar resources.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    today: NaiveDate,
    query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "calendar_events" => workspace
            .calendar
            .events()
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "calendar_occurrences" => {
            let start = query.from.unwrap_or(today);
            let end = query.to.unwrap_or(today + Duration::days(14));
            if end < start {
                return Err(
                    "The calendar_occurrences start date must not be after the end date."
                        .to_owned(),
                );
            }
            workspace
                .calendar
                .occurrences_between(start, end)
                .map_err(error_text)?
                .into_iter()
                .map(|occurrence| {
                    Ok(json!({
                        "date": occurrence.date.to_string(),
                        "event": serde_json::to_value(&occurrence.event)
                            .map_err(|error| format!("Could not serialize calendar event: {error}"))?,
                    }))
                })
                .collect::<Result<Vec<_>, String>>()?
        }
        _ => {
            return Err(format!(
                "Unknown calendar resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one calendar operation.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "calendar.event.create" => {
            ensure_allowed(arguments, EVENT_FIELDS)?;
            let title = required_text(arguments, "title")?;
            let date = super::optional_date(arguments, "event_date")?
                .ok_or_else(|| "The field 'event_date' is required.".to_owned())?;
            let mut draft = CalendarEventDraft::new(date);
            draft.title = title.clone();
            apply_event_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Calendar(CalendarOp::Create(draft)),
                preview: format!("Create calendar event '{title}' on {date}"),
                destructive: false,
            }
        }
        "calendar.event.update" => {
            ensure_allowed(arguments, EVENT_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let event = workspace
                .calendar
                .event(id)
                .map_err(error_text)?
                .ok_or_else(|| "That calendar event no longer exists.".to_owned())?;
            let mut draft = event_draft_from(&event);
            let fields = apply_event_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Calendar(CalendarOp::Update { id, draft }),
                preview: format!(
                    "Update calendar event '{}'{}",
                    event.title,
                    field_summary(&fields)
                ),
                destructive: false,
            }
        }
        "calendar.event.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let event = workspace
                .calendar
                .event(id)
                .map_err(error_text)?
                .ok_or_else(|| "That calendar event no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Calendar(CalendarOp::Delete { id }),
                preview: format!(
                    "Delete calendar event '{}' and all recurring occurrences. This cannot be undone.",
                    event.title
                ),
                destructive: true,
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved calendar operation.
pub(crate) fn execute(
    operation: CalendarOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        CalendarOp::Create(draft) => {
            let event = workspace
                .calendar
                .create_event(draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "created",
                "id": event.id.to_string(),
                "title": event.title,
                "event_date": event.event_date.to_string(),
            }))
        }
        CalendarOp::Update { id, draft } => {
            let event = workspace
                .calendar
                .update_event(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "id": event.id.to_string(),
                "title": event.title,
                "event_date": event.event_date.to_string(),
            }))
        }
        CalendarOp::Delete { id } => {
            workspace.calendar.delete_event(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"calendar.event.create","access":"confirmation","fields":"title (required), notes, location, event_date (required YYYY-MM-DD), start_minute (optional 0-1439), end_minute (optional 1-1440), recurrence (none/daily/weekly/monthly), recurrence_end_date, reminder_minutes_before","description":"Create a local calendar event. Timed events need both start and end minutes."},
            {"type":"calendar.event.update","access":"confirmation","fields":"id (required) plus any event field; omitted fields are preserved","description":"Update one event or an entire recurring series."},
            {"type":"calendar.event.delete","access":"destructive","fields":"id (required)","description":"Delete one event or an entire recurring series."}
        ]
    })
}

fn apply_event_fields(
    arguments: &Value,
    draft: &mut CalendarEventDraft,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "title", &mut draft.title)? {
        fields.push("title".to_owned());
    }
    if apply_string(arguments, "notes", &mut draft.notes)? {
        fields.push("notes".to_owned());
    }
    if apply_string(arguments, "location", &mut draft.location)? {
        fields.push("location".to_owned());
    }
    if arguments.get("event_date").is_some() {
        draft.event_date = super::optional_date(arguments, "event_date")?
            .ok_or_else(|| "The field 'event_date' must be a local date.".to_owned())?;
        fields.push("event_date".to_owned());
    }
    if apply_optional_u16(arguments, "start_minute", &mut draft.start_minute)? {
        fields.push("start_minute".to_owned());
    }
    if apply_optional_u16(arguments, "end_minute", &mut draft.end_minute)? {
        fields.push("end_minute".to_owned());
    }
    if let Some(value) = arguments.get("recurrence") {
        let text = value
            .as_str()
            .ok_or_else(|| "The field 'recurrence' must be a string.".to_owned())?;
        draft.recurrence = CalendarRecurrence::from_storage(text)
            .ok_or_else(|| "Recurrence must be none, daily, weekly or monthly.".to_owned())?;
        fields.push("recurrence".to_owned());
    }
    if apply_optional_date(
        arguments,
        "recurrence_end_date",
        &mut draft.recurrence_end_date,
    )? {
        fields.push("recurrence_end_date".to_owned());
    }
    if apply_optional_u16(
        arguments,
        "reminder_minutes_before",
        &mut draft.reminder_minutes_before,
    )? {
        fields.push("reminder_minutes_before".to_owned());
    }
    Ok(fields)
}

fn apply_optional_u16(
    arguments: &Value,
    name: &str,
    target: &mut Option<u16>,
) -> Result<bool, String> {
    match arguments.get(name) {
        None => Ok(false),
        Some(Value::Null) => {
            *target = None;
            Ok(true)
        }
        Some(value) => {
            let number = value
                .as_u64()
                .and_then(|value| u16::try_from(value).ok())
                .ok_or_else(|| format!("The field '{name}' must be a non-negative integer."))?;
            *target = Some(number);
            Ok(true)
        }
    }
}

fn event_draft_from(event: &CalendarEvent) -> CalendarEventDraft {
    CalendarEventDraft {
        title: event.title.clone(),
        notes: event.notes.clone(),
        location: event.location.clone(),
        event_date: event.event_date,
        start_minute: event.start_minute,
        end_minute: event.end_minute,
        recurrence: event.recurrence,
        recurrence_end_date: event.recurrence_end_date,
        reminder_minutes_before: event.reminder_minutes_before,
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
