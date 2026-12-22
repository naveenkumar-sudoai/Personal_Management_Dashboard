//! SQLite implementation of the wellness repository boundary.

use chrono::{NaiveDate, Weekday};
use pcc_core::{PccError, Result};
use pcc_life::{
    Routine, RoutineId, RoutineSchedule, WellnessLog, WellnessLogId, WellnessRepository,
};
use rusqlite::{OptionalExtension, Row, params, types::Type};

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const ROUTINE_SELECT: &str = "SELECT id, name, description, schedule, weekdays, notes, archived, \
                              created_at, updated_at FROM routines";
const LOG_SELECT: &str = "SELECT id, routine_id, log_date, completed_at, note, created_at, updated_at \
                          FROM wellness_logs";

/// SQLite wellness repository.
#[derive(Clone, Debug)]
pub struct SqliteWellnessRepository {
    database: Database,
}

impl SqliteWellnessRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

impl WellnessRepository for SqliteWellnessRepository {
    fn routines(&self) -> Result<Vec<Routine>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{ROUTINE_SELECT} ORDER BY archived, name COLLATE NOCASE"
            ))
            .map_err(|error| PccError::Database(format!("Prepare routines: {error}")))?;
        let rows = statement
            .query_map([], routine_record)
            .map_err(|error| PccError::Database(format!("Query routines: {error}")))?;
        let mut routines = Vec::new();
        for row in rows {
            routines.push(hydrate_routine(row.map_err(|error| {
                PccError::Database(format!("Read routine: {error}"))
            })?)?);
        }
        Ok(routines)
    }

    fn routine(&self, id: RoutineId) -> Result<Option<Routine>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{ROUTINE_SELECT} WHERE id = ?1"),
                [id.to_string()],
                routine_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read routine: {error}")))?;
        record.map(hydrate_routine).transpose()
    }

    fn save_routine(&self, routine: &Routine) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO routines \
                    (id, name, description, schedule, weekdays, notes, archived, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
                 ON CONFLICT(id) DO UPDATE SET \
                    name = excluded.name, description = excluded.description, \
                    schedule = excluded.schedule, weekdays = excluded.weekdays, \
                    notes = excluded.notes, archived = excluded.archived, \
                    updated_at = excluded.updated_at",
                params![
                    routine.id.to_string(),
                    routine.name,
                    routine.description,
                    routine.schedule.as_str(),
                    weekday_list(&routine.weekdays),
                    routine.notes,
                    routine.archived,
                    format_timestamp(&routine.created_at),
                    format_timestamp(&routine.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save routine: {error}")))?;
        Ok(())
    }

    fn delete_routine(&self, id: RoutineId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM routines WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete routine: {error}")))?;
        Ok(())
    }

    fn logs(&self, routine_id: RoutineId) -> Result<Vec<WellnessLog>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{LOG_SELECT} WHERE routine_id = ?1 ORDER BY log_date DESC"
            ))
            .map_err(|error| PccError::Database(format!("Prepare wellness history: {error}")))?;
        let rows = statement
            .query_map([routine_id.to_string()], log_record)
            .map_err(|error| PccError::Database(format!("Query wellness history: {error}")))?;
        let mut logs = Vec::new();
        for row in rows {
            logs.push(hydrate_log(row.map_err(|error| {
                PccError::Database(format!("Read wellness log: {error}"))
            })?)?);
        }
        Ok(logs)
    }

    fn log_for(&self, routine_id: RoutineId, date: NaiveDate) -> Result<Option<WellnessLog>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{LOG_SELECT} WHERE routine_id = ?1 AND log_date = ?2"),
                params![routine_id.to_string(), date.to_string()],
                log_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read wellness log: {error}")))?;
        record.map(hydrate_log).transpose()
    }

    fn logs_on(&self, date: NaiveDate) -> Result<Vec<WellnessLog>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!("{LOG_SELECT} WHERE log_date = ?1"))
            .map_err(|error| PccError::Database(format!("Prepare daily wellness logs: {error}")))?;
        let rows = statement
            .query_map([date.to_string()], log_record)
            .map_err(|error| PccError::Database(format!("Query daily wellness logs: {error}")))?;
        let mut logs = Vec::new();
        for row in rows {
            logs.push(hydrate_log(row.map_err(|error| {
                PccError::Database(format!("Read wellness log: {error}"))
            })?)?);
        }
        Ok(logs)
    }

    fn save_log(&self, log: &WellnessLog) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO wellness_logs \
                    (id, routine_id, log_date, completed_at, note, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT(id) DO UPDATE SET \
                    completed_at = excluded.completed_at, note = excluded.note, \
                    updated_at = excluded.updated_at",
                params![
                    log.id.to_string(),
                    log.routine_id.to_string(),
                    log.log_date.to_string(),
                    format_timestamp(&log.completed_at),
                    log.note,
                    format_timestamp(&log.created_at),
                    format_timestamp(&log.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save wellness log: {error}")))?;
        Ok(())
    }

    fn delete_log(&self, id: WellnessLogId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM wellness_logs WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete wellness log: {error}")))?;
        Ok(())
    }
}

#[derive(Debug)]
struct RoutineRecord {
    id: RoutineId,
    name: String,
    description: String,
    schedule: String,
    weekdays: String,
    notes: String,
    archived: bool,
    created_at: String,
    updated_at: String,
}

fn routine_record(row: &Row<'_>) -> rusqlite::Result<RoutineRecord> {
    let id: String = row.get("id")?;
    Ok(RoutineRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        description: row.get("description")?,
        schedule: row.get("schedule")?,
        weekdays: row.get("weekdays")?,
        notes: row.get("notes")?,
        archived: row.get("archived")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_routine(record: RoutineRecord) -> Result<Routine> {
    Ok(Routine {
        id: record.id,
        name: record.name,
        description: record.description,
        schedule: RoutineSchedule::from_storage(&record.schedule).ok_or_else(|| {
            PccError::Database(format!(
                "Invalid routine schedule stored: {}",
                record.schedule
            ))
        })?,
        weekdays: parse_weekdays(&record.weekdays)?,
        notes: record.notes,
        archived: record.archived,
        created_at: parse_timestamp(&record.created_at, "routine creation")?,
        updated_at: parse_timestamp(&record.updated_at, "routine update")?,
    })
}

#[derive(Debug)]
struct LogRecord {
    id: WellnessLogId,
    routine_id: RoutineId,
    log_date: String,
    completed_at: String,
    note: String,
    created_at: String,
    updated_at: String,
}

fn log_record(row: &Row<'_>) -> rusqlite::Result<LogRecord> {
    let id: String = row.get("id")?;
    let routine_id: String = row.get("routine_id")?;
    Ok(LogRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        routine_id: routine_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        log_date: row.get("log_date")?,
        completed_at: row.get("completed_at")?,
        note: row.get("note")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_log(record: LogRecord) -> Result<WellnessLog> {
    Ok(WellnessLog {
        id: record.id,
        routine_id: record.routine_id,
        log_date: parse_date(&record.log_date, "wellness log")?,
        completed_at: parse_timestamp(&record.completed_at, "wellness completion")?,
        note: record.note,
        created_at: parse_timestamp(&record.created_at, "wellness log creation")?,
        updated_at: parse_timestamp(&record.updated_at, "wellness log update")?,
    })
}

fn weekday_list(weekdays: &[Weekday]) -> String {
    weekdays
        .iter()
        .map(|weekday| weekday.num_days_from_monday().to_string())
        .collect::<Vec<_>>()
        .join(",")
}

fn parse_weekdays(value: &str) -> Result<Vec<Weekday>> {
    let mut weekdays = Vec::new();
    for raw in value
        .split(',')
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
    {
        let number: u8 = raw
            .parse()
            .map_err(|error| PccError::Database(format!("Invalid routine weekday: {error}")))?;
        let weekday = Weekday::try_from(number)
            .map_err(|_| PccError::Database(format!("Routine weekday out of range: {number}")))?;
        weekdays.push(weekday);
    }
    Ok(weekdays)
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} date stored in the database: {error}"
        ))
    })
}
