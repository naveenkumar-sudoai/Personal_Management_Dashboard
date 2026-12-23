//! SQLite persistence for reminders and completion logs.

use chrono::{NaiveDate, Weekday};
use pcc_core::{PccError, Result};
use pcc_life::{
    Reminder, ReminderId, ReminderLog, ReminderLogId, ReminderRepository, ReminderSchedule,
    weekday_from_label, weekday_name,
};
use rusqlite::{OptionalExtension, Row, params};

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const REMINDER_SELECT: &str = "SELECT id, title, notes, schedule, time_minute, once_date, \
                               weekdays, month_day, enabled, target_module, last_notified_on, \
                               created_at, updated_at FROM reminders";
const LOG_SELECT: &str = "SELECT id, reminder_id, log_date, completed_at, note, created_at \
                          FROM reminder_logs";

/// SQLite reminder repository.
#[derive(Clone, Debug)]
pub struct SqliteReminderRepository {
    database: Database,
}

impl SqliteReminderRepository {
    /// Bind to an opened database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

impl ReminderRepository for SqliteReminderRepository {
    fn reminders(&self) -> Result<Vec<Reminder>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{REMINDER_SELECT} ORDER BY enabled DESC, time_minute, title COLLATE NOCASE"
            ))
            .map_err(|error| PccError::Database(format!("Prepare reminders: {error}")))?;
        let rows = statement
            .query_map([], reminder_record)
            .map_err(|error| PccError::Database(format!("Query reminders: {error}")))?;
        let mut reminders = Vec::new();
        for row in rows {
            reminders.push(hydrate_reminder(row.map_err(|error| {
                PccError::Database(format!("Read reminder: {error}"))
            })?)?);
        }
        Ok(reminders)
    }

    fn reminder(&self, id: ReminderId) -> Result<Option<Reminder>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{REMINDER_SELECT} WHERE id = ?1"),
                [id.to_string()],
                reminder_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read reminder: {error}")))?;
        record.map(hydrate_reminder).transpose()
    }

    fn save_reminder(&self, reminder: &Reminder) -> Result<()> {
        let connection = self.database.lock()?;
        let (once_date, weekdays, month_day) = schedule_columns(&reminder.schedule);
        connection
            .execute(
                "INSERT INTO reminders \
                    (id, title, notes, schedule, time_minute, once_date, weekdays, month_day, \
                     enabled, target_module, last_notified_on, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) \
                 ON CONFLICT(id) DO UPDATE SET \
                    title = excluded.title, notes = excluded.notes, schedule = excluded.schedule, \
                    time_minute = excluded.time_minute, once_date = excluded.once_date, \
                    weekdays = excluded.weekdays, month_day = excluded.month_day, \
                    enabled = excluded.enabled, target_module = excluded.target_module, \
                    last_notified_on = excluded.last_notified_on, updated_at = excluded.updated_at",
                params![
                    reminder.id.to_string(),
                    reminder.title,
                    reminder.notes,
                    reminder.schedule.kind(),
                    reminder.time_minute,
                    once_date,
                    weekdays,
                    month_day,
                    i64::from(reminder.enabled),
                    reminder.target_module.as_deref().unwrap_or(""),
                    reminder.last_notified_on.map(|date| date.to_string()),
                    format_timestamp(&reminder.created_at),
                    format_timestamp(&reminder.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save reminder: {error}")))?;
        Ok(())
    }

    fn delete_reminder(&self, id: ReminderId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM reminders WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete reminder: {error}")))?;
        Ok(())
    }

    fn logs_for_reminder(&self, reminder_id: ReminderId) -> Result<Vec<ReminderLog>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{LOG_SELECT} WHERE reminder_id = ?1 ORDER BY log_date DESC, created_at DESC"
            ))
            .map_err(|error| PccError::Database(format!("Prepare reminder logs: {error}")))?;
        let rows = statement
            .query_map([reminder_id.to_string()], log_record)
            .map_err(|error| PccError::Database(format!("Query reminder logs: {error}")))?;
        let mut logs = Vec::new();
        for row in rows {
            logs.push(hydrate_log(row.map_err(|error| {
                PccError::Database(format!("Read reminder log: {error}"))
            })?)?);
        }
        Ok(logs)
    }

    fn logs_on(&self, date: NaiveDate) -> Result<Vec<ReminderLog>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{LOG_SELECT} WHERE log_date = ?1 ORDER BY created_at DESC"
            ))
            .map_err(|error| PccError::Database(format!("Prepare reminder logs: {error}")))?;
        let rows = statement
            .query_map([date.to_string()], log_record)
            .map_err(|error| PccError::Database(format!("Query reminder logs: {error}")))?;
        let mut logs = Vec::new();
        for row in rows {
            logs.push(hydrate_log(row.map_err(|error| {
                PccError::Database(format!("Read reminder log: {error}"))
            })?)?);
        }
        Ok(logs)
    }

    fn log_for(&self, reminder_id: ReminderId, date: NaiveDate) -> Result<Option<ReminderLog>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{LOG_SELECT} WHERE reminder_id = ?1 AND log_date = ?2"),
                params![reminder_id.to_string(), date.to_string()],
                log_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read reminder log: {error}")))?;
        record.map(hydrate_log).transpose()
    }

    fn save_log(&self, log: &ReminderLog) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO reminder_logs \
                    (id, reminder_id, log_date, completed_at, note, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6) \
                 ON CONFLICT(id) DO UPDATE SET \
                    completed_at = excluded.completed_at, note = excluded.note",
                params![
                    log.id.to_string(),
                    log.reminder_id.to_string(),
                    log.log_date.to_string(),
                    format_timestamp(&log.completed_at),
                    log.note,
                    format_timestamp(&log.created_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save reminder log: {error}")))?;
        Ok(())
    }

    fn delete_log(&self, id: ReminderLogId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM reminder_logs WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete reminder log: {error}")))?;
        Ok(())
    }
}

struct ReminderRecord {
    id: String,
    title: String,
    notes: String,
    schedule: String,
    time_minute: u16,
    once_date: Option<String>,
    weekdays: String,
    month_day: Option<u8>,
    enabled: bool,
    target_module: String,
    last_notified_on: Option<String>,
    created_at: String,
    updated_at: String,
}

fn reminder_record(row: &Row<'_>) -> rusqlite::Result<ReminderRecord> {
    Ok(ReminderRecord {
        id: row.get(0)?,
        title: row.get(1)?,
        notes: row.get(2)?,
        schedule: row.get(3)?,
        time_minute: row.get(4)?,
        once_date: row.get(5)?,
        weekdays: row.get(6)?,
        month_day: row.get(7)?,
        enabled: row.get::<_, i64>(8)? != 0,
        target_module: row.get(9)?,
        last_notified_on: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn hydrate_reminder(record: ReminderRecord) -> Result<Reminder> {
    let schedule = match record.schedule.as_str() {
        "once" => ReminderSchedule::Once {
            date: record
                .once_date
                .as_deref()
                .and_then(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
                .ok_or_else(|| {
                    PccError::Database("A one-time reminder has no valid date.".to_owned())
                })?,
        },
        "daily" => ReminderSchedule::Daily,
        "weekly" => ReminderSchedule::Weekly {
            weekdays: parse_weekdays(&record.weekdays)?,
        },
        "monthly" => ReminderSchedule::Monthly {
            day: record
                .month_day
                .ok_or_else(|| PccError::Database("A monthly reminder has no day.".to_owned()))?,
        },
        other => {
            return Err(PccError::Database(format!(
                "Unknown reminder schedule '{other}'."
            )));
        }
    };
    Ok(Reminder {
        id: record
            .id
            .parse()
            .map_err(|error| PccError::Database(format!("Reminder has an invalid id: {error}")))?,
        title: record.title,
        notes: record.notes,
        schedule,
        time_minute: record.time_minute,
        enabled: record.enabled,
        target_module: (!record.target_module.is_empty()).then_some(record.target_module),
        last_notified_on: record
            .last_notified_on
            .and_then(|value| NaiveDate::parse_from_str(&value, "%Y-%m-%d").ok()),
        created_at: parse_timestamp(&record.created_at, "Reminder created_at")?,
        updated_at: parse_timestamp(&record.updated_at, "Reminder updated_at")?,
    })
}

fn schedule_columns(schedule: &ReminderSchedule) -> (Option<String>, String, Option<u8>) {
    match schedule {
        ReminderSchedule::Once { date } => (Some(date.to_string()), String::new(), None),
        ReminderSchedule::Daily => (None, String::new(), None),
        ReminderSchedule::Weekly { weekdays } => (
            None,
            weekdays
                .iter()
                .map(|day| weekday_name(*day))
                .collect::<Vec<_>>()
                .join(","),
            None,
        ),
        ReminderSchedule::Monthly { day } => (None, String::new(), Some(*day)),
    }
}

fn parse_weekdays(value: &str) -> Result<Vec<Weekday>> {
    let mut days = Vec::new();
    for item in value.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let day = weekday_from_label(item)
            .ok_or_else(|| PccError::Database(format!("Unknown reminder weekday '{item}'.")))?;
        days.push(day);
    }
    Ok(days)
}

struct LogRecord {
    id: String,
    reminder_id: String,
    log_date: String,
    completed_at: String,
    note: String,
    created_at: String,
}

fn log_record(row: &Row<'_>) -> rusqlite::Result<LogRecord> {
    Ok(LogRecord {
        id: row.get(0)?,
        reminder_id: row.get(1)?,
        log_date: row.get(2)?,
        completed_at: row.get(3)?,
        note: row.get(4)?,
        created_at: row.get(5)?,
    })
}

fn hydrate_log(record: LogRecord) -> Result<ReminderLog> {
    Ok(ReminderLog {
        id: record.id.parse().map_err(|error| {
            PccError::Database(format!("Reminder log has an invalid id: {error}"))
        })?,
        reminder_id: record.reminder_id.parse().map_err(|error| {
            PccError::Database(format!("Reminder log has an invalid reminder id: {error}"))
        })?,
        log_date: NaiveDate::parse_from_str(&record.log_date, "%Y-%m-%d")
            .map_err(|_| PccError::Database("Reminder log has an invalid date.".to_owned()))?,
        completed_at: parse_timestamp(&record.completed_at, "Reminder completed_at")?,
        note: record.note,
        created_at: parse_timestamp(&record.created_at, "Reminder log created_at")?,
    })
}
