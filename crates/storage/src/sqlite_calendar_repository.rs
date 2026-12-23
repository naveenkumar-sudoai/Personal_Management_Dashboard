//! SQLite implementation of the calendar repository boundary.

use chrono::NaiveDate;
use pcc_core::{PccError, Result};
use pcc_life::{CalendarEvent, CalendarEventId, CalendarRecurrence, CalendarRepository};
use rusqlite::{OptionalExtension, Row, params};

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const EVENT_SELECT: &str = "SELECT id, title, notes, location, event_date, start_minute, \
                            end_minute, recurrence, recurrence_end_date, reminder_minutes_before, \
                            created_at, updated_at FROM calendar_events";

/// SQLite calendar event repository.
#[derive(Clone, Debug)]
pub struct SqliteCalendarRepository {
    database: Database,
}

impl SqliteCalendarRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

impl CalendarRepository for SqliteCalendarRepository {
    fn events(&self) -> Result<Vec<CalendarEvent>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{EVENT_SELECT} ORDER BY event_date, start_minute IS NULL, start_minute, title"
            ))
            .map_err(|error| PccError::Database(format!("Prepare calendar events: {error}")))?;
        let rows = statement
            .query_map([], event_record)
            .map_err(|error| PccError::Database(format!("Query calendar events: {error}")))?;
        let mut events = Vec::new();
        for row in rows {
            events.push(hydrate_event(row.map_err(|error| {
                PccError::Database(format!("Read calendar event row: {error}"))
            })?)?);
        }
        Ok(events)
    }

    fn event(&self, id: CalendarEventId) -> Result<Option<CalendarEvent>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{EVENT_SELECT} WHERE id = ?1"),
                [id.to_string()],
                event_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read calendar event: {error}")))?;
        record.map(hydrate_event).transpose()
    }

    fn save_event(&self, event: &CalendarEvent) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO calendar_events
                    (id, title, notes, location, event_date, start_minute, end_minute,
                     recurrence, recurrence_end_date, reminder_minutes_before, created_at,
                     updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    notes = excluded.notes,
                    location = excluded.location,
                    event_date = excluded.event_date,
                    start_minute = excluded.start_minute,
                    end_minute = excluded.end_minute,
                    recurrence = excluded.recurrence,
                    recurrence_end_date = excluded.recurrence_end_date,
                    reminder_minutes_before = excluded.reminder_minutes_before,
                    updated_at = excluded.updated_at",
                params![
                    event.id.to_string(),
                    event.title,
                    event.notes,
                    event.location,
                    event.event_date.to_string(),
                    event.start_minute,
                    event.end_minute,
                    event.recurrence.as_str(),
                    event.recurrence_end_date.map(|date| date.to_string()),
                    event.reminder_minutes_before,
                    format_timestamp(&event.created_at),
                    format_timestamp(&event.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save calendar event: {error}")))?;
        Ok(())
    }

    fn delete_event(&self, id: CalendarEventId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM calendar_events WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete calendar event: {error}")))?;
        Ok(())
    }
}

#[derive(Debug)]
struct EventRecord {
    id: String,
    title: String,
    notes: String,
    location: String,
    event_date: String,
    start_minute: Option<i64>,
    end_minute: Option<i64>,
    recurrence: String,
    recurrence_end_date: Option<String>,
    reminder_minutes_before: Option<i64>,
    created_at: String,
    updated_at: String,
}

fn event_record(row: &Row<'_>) -> rusqlite::Result<EventRecord> {
    Ok(EventRecord {
        id: row.get("id")?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        location: row.get("location")?,
        event_date: row.get("event_date")?,
        start_minute: row.get("start_minute")?,
        end_minute: row.get("end_minute")?,
        recurrence: row.get("recurrence")?,
        recurrence_end_date: row.get("recurrence_end_date")?,
        reminder_minutes_before: row.get("reminder_minutes_before")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_event(record: EventRecord) -> Result<CalendarEvent> {
    let recurrence = CalendarRecurrence::from_storage(&record.recurrence).ok_or_else(|| {
        PccError::Database(format!(
            "Invalid calendar recurrence stored in the database: {}",
            record.recurrence
        ))
    })?;
    Ok(CalendarEvent {
        id: parse_id(&record.id, "calendar event")?,
        title: record.title,
        notes: record.notes,
        location: record.location,
        event_date: parse_date(&record.event_date, "calendar event")?,
        start_minute: record
            .start_minute
            .map(|value| minute(value, "start"))
            .transpose()?,
        end_minute: record
            .end_minute
            .map(|value| minute(value, "end"))
            .transpose()?,
        recurrence,
        recurrence_end_date: record
            .recurrence_end_date
            .as_deref()
            .map(|value| parse_date(value, "recurrence end"))
            .transpose()?,
        reminder_minutes_before: record
            .reminder_minutes_before
            .map(|value| minute(value, "reminder"))
            .transpose()?,
        created_at: parse_timestamp(&record.created_at, "calendar event creation")?,
        updated_at: parse_timestamp(&record.updated_at, "calendar event update")?,
    })
}

fn minute(value: i64, field: &str) -> Result<u16> {
    u16::try_from(value).map_err(|_| {
        PccError::Database(format!(
            "Invalid calendar {field} minute stored in the database: {value}"
        ))
    })
}

fn parse_id(value: &str, field: &str) -> Result<CalendarEventId> {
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
