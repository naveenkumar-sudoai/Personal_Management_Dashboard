//! Wellness routines, daily/weekly schedules and completion history.

use std::collections::HashSet;

use chrono::{DateTime, Datelike, NaiveDate, Utc, Weekday};
use pcc_core::{PccError, Result};
use serde::{Deserialize, Serialize};

use crate::ids::{RoutineId, WellnessLogId};

/// Maximum routine name length.
pub const MAX_ROUTINE_NAME_CHARS: usize = 120;
/// Maximum routine description length.
pub const MAX_ROUTINE_DESCRIPTION_CHARS: usize = 4_000;
/// Maximum routine notes length.
pub const MAX_ROUTINE_NOTES_CHARS: usize = 20_000;
/// Maximum note length per completion.
pub const MAX_WELLNESS_NOTE_CHARS: usize = 4_000;

/// Whether a routine applies every day or on selected weekdays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutineSchedule {
    /// Applies every calendar day.
    #[default]
    Daily,
    /// Applies on selected weekdays.
    Weekly,
}

impl RoutineSchedule {
    /// Every schedule option.
    pub const ALL: [Self; 2] = [Self::Daily, Self::Weekly];

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
        }
    }

    /// Stable database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::Weekly => "weekly",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            _ => None,
        }
    }
}

/// A personal routine or practice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Routine {
    /// Identifier.
    pub id: RoutineId,
    /// Required name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Daily or weekly schedule.
    pub schedule: RoutineSchedule,
    /// Selected weekdays for weekly schedules, sorted Monday first.
    pub weekdays: Vec<Weekday>,
    /// Optional Markdown notes (steps, intentions, links).
    pub notes: String,
    /// Whether the routine is archived.
    pub archived: bool,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

impl Routine {
    /// Whether this routine is due on a date.
    pub fn is_due(&self, date: NaiveDate) -> bool {
        if self.archived {
            return false;
        }
        match self.schedule {
            RoutineSchedule::Daily => true,
            RoutineSchedule::Weekly => self.weekdays.contains(&date.weekday()),
        }
    }

    /// Human-readable schedule label.
    pub fn schedule_label(&self) -> String {
        match self.schedule {
            RoutineSchedule::Daily => "Every day".to_owned(),
            RoutineSchedule::Weekly => self
                .weekdays
                .iter()
                .map(|weekday| weekday.to_string())
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

/// User-entered routine fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineDraft {
    /// Required name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Daily or weekly schedule.
    pub schedule: RoutineSchedule,
    /// Selected weekdays for weekly schedules.
    pub weekdays: Vec<Weekday>,
    /// Optional Markdown notes.
    pub notes: String,
}

impl RoutineDraft {
    /// Start a daily routine draft.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            schedule: RoutineSchedule::Daily,
            weekdays: Vec::new(),
            notes: String::new(),
        }
    }
}

impl Default for RoutineDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// One completion record for a routine on a date.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WellnessLog {
    /// Identifier.
    pub id: WellnessLogId,
    /// Routine.
    pub routine_id: RoutineId,
    /// Local date.
    pub log_date: NaiveDate,
    /// Completion timestamp in UTC.
    pub completed_at: DateTime<Utc>,
    /// Optional note.
    pub note: String,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// Wellness list filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WellnessFilter {
    /// Case-insensitive search over name, description and notes.
    pub search: String,
    /// Include archived routines.
    pub include_archived: bool,
}

/// Persistence operations for routines and completion logs.
pub trait WellnessRepository: Send + Sync {
    /// All routines with weekly days loaded.
    fn routines(&self) -> Result<Vec<Routine>>;
    /// Look up one routine.
    fn routine(&self, id: RoutineId) -> Result<Option<Routine>>;
    /// Insert or update routine fields.
    fn save_routine(&self, routine: &Routine) -> Result<()>;
    /// Delete a routine and its logs.
    fn delete_routine(&self, id: RoutineId) -> Result<()>;
    /// Completion history for a routine, newest first.
    fn logs(&self, routine_id: RoutineId) -> Result<Vec<WellnessLog>>;
    /// Completion record for one routine and date.
    fn log_for(&self, routine_id: RoutineId, date: NaiveDate) -> Result<Option<WellnessLog>>;
    /// Completion records for every routine on a date.
    fn logs_on(&self, date: NaiveDate) -> Result<Vec<WellnessLog>>;
    /// Insert or update a completion record.
    fn save_log(&self, log: &WellnessLog) -> Result<()>;
    /// Delete a completion record.
    fn delete_log(&self, id: WellnessLogId) -> Result<()>;
}

/// Wellness validation, schedule and completion operations.
#[derive(Clone, Debug)]
pub struct WellnessService<R> {
    repository: R,
}

impl<R: WellnessRepository> WellnessService<R> {
    /// Wrap a wellness repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// Routines matching the filter, non-archived first.
    pub fn routines(&self, filter: &WellnessFilter) -> Result<Vec<Routine>> {
        let search = filter.search.trim().to_lowercase();
        let mut routines = self.repository.routines()?;
        routines.retain(|routine| {
            (filter.include_archived || !routine.archived)
                && (search.is_empty()
                    || routine.name.to_lowercase().contains(&search)
                    || routine.description.to_lowercase().contains(&search)
                    || routine.notes.to_lowercase().contains(&search))
        });
        routines.sort_by(|left, right| {
            left.archived
                .cmp(&right.archived)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        Ok(routines)
    }

    /// Look up one routine.
    pub fn routine(&self, id: RoutineId) -> Result<Option<Routine>> {
        self.repository.routine(id)
    }

    /// Create a routine.
    pub fn create_routine(&self, draft: RoutineDraft, now: DateTime<Utc>) -> Result<Routine> {
        let draft = normalize_draft(draft)?;
        let routine = Routine {
            id: RoutineId::new(),
            name: draft.name,
            description: draft.description,
            schedule: draft.schedule,
            weekdays: draft.weekdays,
            notes: draft.notes,
            archived: false,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_routine(&routine)?;
        Ok(routine)
    }

    /// Update a routine.
    pub fn update_routine(
        &self,
        id: RoutineId,
        draft: RoutineDraft,
        now: DateTime<Utc>,
    ) -> Result<Routine> {
        let draft = normalize_draft(draft)?;
        let existing = self
            .repository
            .routine(id)?
            .ok_or_else(|| PccError::not_found("That routine no longer exists."))?;
        let updated = Routine {
            name: draft.name,
            description: draft.description,
            schedule: draft.schedule,
            weekdays: draft.weekdays,
            notes: draft.notes,
            updated_at: now,
            ..existing
        };
        self.repository.save_routine(&updated)?;
        Ok(updated)
    }

    /// Archive or restore a routine.
    pub fn set_archived(
        &self,
        id: RoutineId,
        archived: bool,
        now: DateTime<Utc>,
    ) -> Result<Routine> {
        let existing = self
            .repository
            .routine(id)?
            .ok_or_else(|| PccError::not_found("That routine no longer exists."))?;
        let updated = Routine {
            archived,
            updated_at: now,
            ..existing
        };
        self.repository.save_routine(&updated)?;
        Ok(updated)
    }

    /// Delete a routine.
    pub fn delete_routine(&self, id: RoutineId) -> Result<()> {
        self.repository.delete_routine(id)
    }

    /// Completion history for a routine.
    pub fn logs(&self, routine_id: RoutineId) -> Result<Vec<WellnessLog>> {
        self.repository.logs(routine_id)
    }

    /// Completion record for one routine and date.
    pub fn log_for(&self, routine_id: RoutineId, date: NaiveDate) -> Result<Option<WellnessLog>> {
        self.repository.log_for(routine_id, date)
    }

    /// Completion records for every routine on a date.
    pub fn logs_on(&self, date: NaiveDate) -> Result<Vec<WellnessLog>> {
        self.repository.logs_on(date)
    }

    /// Mark a routine complete or incomplete for a date.
    pub fn set_completed(
        &self,
        routine_id: RoutineId,
        date: NaiveDate,
        completed: bool,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let note = note.trim();
        if note.chars().count() > MAX_WELLNESS_NOTE_CHARS {
            return Err(PccError::validation(format!(
                "Completion notes must be {MAX_WELLNESS_NOTE_CHARS} characters or fewer."
            )));
        }
        if !completed {
            if let Some(existing) = self.repository.log_for(routine_id, date)? {
                self.repository.delete_log(existing.id)?;
            }
            return Ok(());
        }
        self.routine(routine_id)?
            .ok_or_else(|| PccError::not_found("That routine no longer exists."))?;
        let existing = self.repository.log_for(routine_id, date)?;
        let log = match existing {
            Some(existing) => WellnessLog {
                completed_at: now,
                note: if note.is_empty() {
                    existing.note
                } else {
                    note.to_owned()
                },
                updated_at: now,
                ..existing
            },
            None => WellnessLog {
                id: WellnessLogId::new(),
                routine_id,
                log_date: date,
                completed_at: now,
                note: note.to_owned(),
                created_at: now,
                updated_at: now,
            },
        };
        self.repository.save_log(&log)
    }
}

fn normalize_draft(mut draft: RoutineDraft) -> Result<RoutineDraft> {
    draft.name = draft.name.trim().to_owned();
    draft.description = draft.description.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    if draft.name.is_empty() {
        return Err(PccError::validation("A routine needs a name."));
    }
    if draft.name.chars().count() > MAX_ROUTINE_NAME_CHARS {
        return Err(PccError::validation(format!(
            "Routine names must be {MAX_ROUTINE_NAME_CHARS} characters or fewer."
        )));
    }
    if draft.description.chars().count() > MAX_ROUTINE_DESCRIPTION_CHARS {
        return Err(PccError::validation(format!(
            "Routine descriptions must be {MAX_ROUTINE_DESCRIPTION_CHARS} characters or fewer."
        )));
    }
    if draft.notes.chars().count() > MAX_ROUTINE_NOTES_CHARS {
        return Err(PccError::validation(format!(
            "Routine notes must be {MAX_ROUTINE_NOTES_CHARS} characters or fewer."
        )));
    }
    match draft.schedule {
        RoutineSchedule::Daily => draft.weekdays.clear(),
        RoutineSchedule::Weekly => {
            if draft.weekdays.is_empty() {
                return Err(PccError::validation(
                    "Choose at least one weekday for a weekly routine.",
                ));
            }
            let mut seen = HashSet::new();
            draft.weekdays.retain(|weekday| seen.insert(*weekday));
            draft.weekdays.sort_by_key(Weekday::num_days_from_monday);
        }
    }
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_and_weekly_due_dates() {
        let now = Utc::now();
        let mut routine = Routine {
            id: RoutineId::new(),
            name: "Stretch".to_owned(),
            description: String::new(),
            schedule: RoutineSchedule::Daily,
            weekdays: vec![],
            notes: String::new(),
            archived: false,
            created_at: now,
            updated_at: now,
        };
        let monday = NaiveDate::from_ymd_opt(2026, 12, 21).expect("date");
        assert!(routine.is_due(monday));
        routine.schedule = RoutineSchedule::Weekly;
        routine.weekdays = vec![Weekday::Mon, Weekday::Wed];
        assert!(routine.is_due(monday));
        assert!(!routine.is_due(NaiveDate::from_ymd_opt(2026, 12, 22).expect("date")));
        routine.archived = true;
        assert!(!routine.is_due(monday));
    }

    #[test]
    fn weekly_validation_requires_a_day_and_deduplicates() {
        let weekly = RoutineDraft {
            name: " Walk ".to_owned(),
            description: String::new(),
            schedule: RoutineSchedule::Weekly,
            weekdays: vec![Weekday::Fri, Weekday::Mon, Weekday::Fri],
            notes: String::new(),
        };
        let normalized = normalize_draft(weekly).expect("normalize");
        assert_eq!(normalized.name, "Walk");
        assert_eq!(normalized.weekdays, vec![Weekday::Mon, Weekday::Fri]);
        let missing = RoutineDraft {
            schedule: RoutineSchedule::Weekly,
            ..RoutineDraft::new()
        };
        assert!(normalize_draft(missing).is_err());
    }
}
