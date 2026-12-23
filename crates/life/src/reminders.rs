//! Recurring local reminders and their completion logs.
//!
//! Reminders are independent records. A reminder may name a target module for
//! navigation, but it never owns records from another module.

use chrono::{DateTime, Datelike, Local, NaiveDate, Timelike, Utc, Weekday};
use pcc_core::{PccError, Result};
use serde::{Deserialize, Serialize};

use crate::ids::{ReminderId, ReminderLogId};

/// Maximum reminder title length.
pub const MAX_REMINDER_TITLE_CHARS: usize = 200;
/// Maximum reminder notes length.
pub const MAX_REMINDER_NOTES_CHARS: usize = 20_000;
/// Maximum log note length.
pub const MAX_REMINDER_LOG_NOTE_CHARS: usize = 4_000;

/// When a reminder repeats.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReminderSchedule {
    /// One occurrence on a local date.
    Once {
        /// Local date.
        date: NaiveDate,
    },
    /// Every local day.
    Daily,
    /// Selected local weekdays.
    Weekly {
        /// Weekdays in Monday-first order.
        weekdays: Vec<Weekday>,
    },
    /// A day of each local month. Days past month end clamp to the last day.
    Monthly {
        /// Day of month, 1..=31.
        day: u8,
    },
}

impl ReminderSchedule {
    /// Stable database key.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Once { .. } => "once",
            Self::Daily => "daily",
            Self::Weekly { .. } => "weekly",
            Self::Monthly { .. } => "monthly",
        }
    }

    /// Human-readable schedule.
    pub fn label(&self) -> String {
        match self {
            Self::Once { date } => format!("Once on {date}"),
            Self::Daily => "Daily".to_owned(),
            Self::Weekly { weekdays } => {
                let names = weekdays
                    .iter()
                    .map(|day| weekday_name(*day))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("Weekly on {names}")
            }
            Self::Monthly { day } => format!("Monthly on day {day}"),
        }
    }
}

/// One reminder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    /// Identifier.
    pub id: ReminderId,
    /// Required title.
    pub title: String,
    /// Optional notes.
    pub notes: String,
    /// Repeat rule.
    pub schedule: ReminderSchedule,
    /// Local time of day in minutes after midnight.
    pub time_minute: u16,
    /// Whether notifications are enabled.
    pub enabled: bool,
    /// Optional target module id for navigation.
    pub target_module: Option<String>,
    /// Date on which the last notification was shown.
    pub last_notified_on: Option<NaiveDate>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

impl Reminder {
    /// Local time formatted as 24-hour HH:MM.
    pub fn time_label(&self) -> String {
        format!("{:02}:{:02}", self.time_minute / 60, self.time_minute % 60)
    }

    /// Whether the schedule has an occurrence on this local date. A one-time
    /// reminder stays overdue after its date until the user completes it.
    pub fn occurs_on(&self, date: NaiveDate) -> bool {
        match &self.schedule {
            ReminderSchedule::Once { date: scheduled } => date >= *scheduled,
            ReminderSchedule::Daily => true,
            ReminderSchedule::Weekly { weekdays } => weekdays.contains(&date.weekday()),
            ReminderSchedule::Monthly { day } => {
                let last_day = last_day_of_month(date);
                let resolved = u32::from(*day).min(last_day);
                date.day() == resolved
            }
        }
    }

    /// Whether this is a past one-time occurrence that is not yet done.
    pub fn is_overdue_on(&self, date: NaiveDate) -> bool {
        matches!(&self.schedule, ReminderSchedule::Once { date: scheduled } if date > *scheduled)
    }

    /// Whether the reminder's local time has arrived at the supplied local time.
    pub fn time_reached(&self, local_time: chrono::NaiveTime) -> bool {
        let minute = local_time.hour() * 60 + local_time.minute();
        u32::from(self.time_minute) <= minute
    }

    /// Whether this reminder should be surfaced at the supplied local datetime.
    pub fn is_due_at(&self, now: chrono::NaiveDateTime) -> bool {
        self.enabled && self.occurs_on(now.date()) && self.time_reached(now.time())
    }

    /// Next local due date after a date, used by the UI and tests.
    pub fn next_due_after(&self, date: NaiveDate) -> Option<NaiveDate> {
        match &self.schedule {
            ReminderSchedule::Once { date: scheduled } => {
                if *scheduled > date {
                    Some(*scheduled)
                } else {
                    None
                }
            }
            ReminderSchedule::Daily => Some(date + chrono::Duration::days(1)),
            ReminderSchedule::Weekly { weekdays } => {
                if weekdays.is_empty() {
                    return None;
                }
                (1..=7)
                    .map(|offset| date + chrono::Duration::days(offset))
                    .find(|candidate| weekdays.contains(&candidate.weekday()))
            }
            ReminderSchedule::Monthly { day } => {
                let mut year = date.year();
                let mut month = date.month();
                for _ in 0..24 {
                    month += 1;
                    if month > 12 {
                        month = 1;
                        year += 1;
                    }
                    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
                    let resolved = (*day).min(last_day_of_month(first) as u8);
                    let candidate = NaiveDate::from_ymd_opt(year, month, u32::from(resolved))?;
                    if candidate > date {
                        return Some(candidate);
                    }
                }
                None
            }
        }
    }
}

/// User-entered reminder fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReminderDraft {
    /// Required title.
    pub title: String,
    /// Optional notes.
    pub notes: String,
    /// Repeat rule.
    pub schedule: ReminderSchedule,
    /// Local time in minutes after midnight.
    pub time_minute: u16,
    /// Whether notifications are enabled.
    pub enabled: bool,
    /// Optional target module id.
    pub target_module: Option<String>,
}

impl ReminderDraft {
    /// Start a daily reminder at 08:00, disabled target.
    pub fn new() -> Self {
        Self {
            title: String::new(),
            notes: String::new(),
            schedule: ReminderSchedule::Daily,
            time_minute: 8 * 60,
            enabled: true,
            target_module: None,
        }
    }
}

impl Default for ReminderDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// One completed occurrence of a reminder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderLog {
    /// Identifier.
    pub id: ReminderLogId,
    /// Owning reminder.
    pub reminder_id: ReminderId,
    /// Local date completed.
    pub log_date: NaiveDate,
    /// UTC completion timestamp.
    pub completed_at: DateTime<Utc>,
    /// Optional note.
    pub note: String,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
}

/// User-entered completion fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReminderLogDraft {
    /// Local date completed.
    pub log_date: NaiveDate,
    /// Optional note.
    pub note: String,
}

/// Persistence for reminders and completion logs.
pub trait ReminderRepository: Send + Sync {
    /// All reminders, newest/soonest first is not required.
    fn reminders(&self) -> Result<Vec<Reminder>>;
    /// Look up one reminder.
    fn reminder(&self, id: ReminderId) -> Result<Option<Reminder>>;
    /// Insert or update a reminder.
    fn save_reminder(&self, reminder: &Reminder) -> Result<()>;
    /// Delete a reminder and its logs.
    fn delete_reminder(&self, id: ReminderId) -> Result<()>;
    /// Logs for one reminder, newest date first.
    fn logs_for_reminder(&self, reminder_id: ReminderId) -> Result<Vec<ReminderLog>>;
    /// Logs on a local date.
    fn logs_on(&self, date: NaiveDate) -> Result<Vec<ReminderLog>>;
    /// One log for a reminder and date.
    fn log_for(&self, reminder_id: ReminderId, date: NaiveDate) -> Result<Option<ReminderLog>>;
    /// Insert or update a log.
    fn save_log(&self, log: &ReminderLog) -> Result<()>;
    /// Delete a log.
    fn delete_log(&self, id: ReminderLogId) -> Result<()>;
}

/// Reminder validation and operations.
#[derive(Clone, Debug)]
pub struct ReminderService<R> {
    repository: R,
}

impl<R: ReminderRepository> ReminderService<R> {
    /// Wrap a repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// All reminders.
    pub fn reminders(&self) -> Result<Vec<Reminder>> {
        self.repository.reminders()
    }

    /// One reminder.
    pub fn reminder(&self, id: ReminderId) -> Result<Option<Reminder>> {
        self.repository.reminder(id)
    }

    /// Create a reminder.
    pub fn create_reminder(&self, draft: ReminderDraft, now: DateTime<Utc>) -> Result<Reminder> {
        let draft = normalize_draft(draft)?;
        let reminder = Reminder {
            id: ReminderId::new(),
            title: draft.title,
            notes: draft.notes,
            schedule: draft.schedule,
            time_minute: draft.time_minute,
            enabled: draft.enabled,
            target_module: draft.target_module,
            last_notified_on: None,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_reminder(&reminder)?;
        Ok(reminder)
    }

    /// Update a reminder.
    pub fn update_reminder(
        &self,
        id: ReminderId,
        draft: ReminderDraft,
        now: DateTime<Utc>,
    ) -> Result<Reminder> {
        let draft = normalize_draft(draft)?;
        let existing = self
            .repository
            .reminder(id)?
            .ok_or_else(|| PccError::not_found("That reminder no longer exists."))?;
        let reminder = Reminder {
            title: draft.title,
            notes: draft.notes,
            schedule: draft.schedule,
            time_minute: draft.time_minute,
            enabled: draft.enabled,
            target_module: draft.target_module,
            updated_at: now,
            ..existing
        };
        self.repository.save_reminder(&reminder)?;
        Ok(reminder)
    }

    /// Enable or disable a reminder.
    pub fn set_enabled(
        &self,
        id: ReminderId,
        enabled: bool,
        now: DateTime<Utc>,
    ) -> Result<Reminder> {
        let existing = self
            .repository
            .reminder(id)?
            .ok_or_else(|| PccError::not_found("That reminder no longer exists."))?;
        let reminder = Reminder {
            enabled,
            updated_at: now,
            ..existing
        };
        self.repository.save_reminder(&reminder)?;
        Ok(reminder)
    }

    /// Delete a reminder and its completion logs.
    pub fn delete_reminder(&self, id: ReminderId) -> Result<()> {
        self.repository.delete_reminder(id)
    }

    /// Record that a notification was shown for a local date.
    pub fn mark_notified(
        &self,
        id: ReminderId,
        date: NaiveDate,
        now: DateTime<Utc>,
    ) -> Result<Reminder> {
        let existing = self
            .repository
            .reminder(id)?
            .ok_or_else(|| PccError::not_found("That reminder no longer exists."))?;
        let reminder = Reminder {
            last_notified_on: Some(date),
            updated_at: now,
            ..existing
        };
        self.repository.save_reminder(&reminder)?;
        Ok(reminder)
    }

    /// Record completion for a reminder on a local date. A second call updates
    /// the existing completion rather than creating a duplicate.
    pub fn log_completion(
        &self,
        reminder_id: ReminderId,
        draft: ReminderLogDraft,
        now: DateTime<Utc>,
    ) -> Result<ReminderLog> {
        if self.repository.reminder(reminder_id)?.is_none() {
            return Err(PccError::not_found("That reminder no longer exists."));
        }
        let note = draft.note.trim().to_owned();
        validate_text(&note, MAX_REMINDER_LOG_NOTE_CHARS, "Reminder log notes")?;
        let log = match self.repository.log_for(reminder_id, draft.log_date)? {
            Some(existing) => ReminderLog {
                completed_at: now,
                note,
                ..existing
            },
            None => ReminderLog {
                id: ReminderLogId::new(),
                reminder_id,
                log_date: draft.log_date,
                completed_at: now,
                note,
                created_at: now,
            },
        };
        self.repository.save_log(&log)?;
        Ok(log)
    }

    /// Remove a completion for a reminder on a local date.
    pub fn clear_completion(&self, reminder_id: ReminderId, date: NaiveDate) -> Result<()> {
        if let Some(log) = self.repository.log_for(reminder_id, date)? {
            self.repository.delete_log(log.id)?;
        }
        Ok(())
    }

    /// Completion logs for a reminder.
    pub fn logs(&self, reminder_id: ReminderId) -> Result<Vec<ReminderLog>> {
        self.repository.logs_for_reminder(reminder_id)
    }

    /// Completion logs for a local date.
    pub fn logs_on(&self, date: NaiveDate) -> Result<Vec<ReminderLog>> {
        self.repository.logs_on(date)
    }

    /// One completion for a reminder and date.
    pub fn completion(
        &self,
        reminder_id: ReminderId,
        date: NaiveDate,
    ) -> Result<Option<ReminderLog>> {
        self.repository.log_for(reminder_id, date)
    }
}

fn normalize_draft(mut draft: ReminderDraft) -> Result<ReminderDraft> {
    draft.title = draft.title.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    if draft.title.is_empty() {
        return Err(PccError::validation("A reminder needs a title."));
    }
    validate_text(&draft.title, MAX_REMINDER_TITLE_CHARS, "Reminder titles")?;
    validate_text(&draft.notes, MAX_REMINDER_NOTES_CHARS, "Reminder notes")?;
    if draft.time_minute >= 24 * 60 {
        return Err(PccError::validation(
            "Reminder time must be between 00:00 and 23:59.",
        ));
    }
    draft.schedule = match draft.schedule {
        ReminderSchedule::Weekly { mut weekdays } => {
            weekdays.sort_by_key(|day| day.num_days_from_monday());
            weekdays.dedup();
            if weekdays.is_empty() {
                return Err(PccError::validation(
                    "A weekly reminder needs at least one weekday.",
                ));
            }
            ReminderSchedule::Weekly { weekdays }
        }
        ReminderSchedule::Monthly { day } => {
            if !(1..=31).contains(&day) {
                return Err(PccError::validation(
                    "A monthly reminder day must be between 1 and 31.",
                ));
            }
            ReminderSchedule::Monthly { day }
        }
        other => other,
    };
    draft.target_module = draft
        .target_module
        .map(|module| module.trim().to_owned())
        .filter(|module| !module.is_empty());
    if let Some(module) = &draft.target_module
        && pcc_core::module(module).is_none()
    {
        return Err(PccError::validation("Unknown reminder target module."));
    }
    Ok(draft)
}

fn validate_text(value: &str, limit: usize, label: &str) -> Result<()> {
    if value.chars().count() > limit {
        return Err(PccError::validation(format!(
            "{label} must be {limit} characters or fewer."
        )));
    }
    Ok(())
}

fn last_day_of_month(date: NaiveDate) -> u32 {
    let (year, month) = (date.year(), date.month());
    let first_next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    first_next
        .and_then(|next| next.pred_opt())
        .map(|last| last.day())
        .unwrap_or(31)
}

/// Three-letter weekday label.
pub fn weekday_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

/// Parse a stored weekday label.
pub fn weekday_from_label(value: &str) -> Option<Weekday> {
    match value.trim().to_ascii_lowercase().as_str() {
        "mon" => Some(Weekday::Mon),
        "tue" => Some(Weekday::Tue),
        "wed" => Some(Weekday::Wed),
        "thu" => Some(Weekday::Thu),
        "fri" => Some(Weekday::Fri),
        "sat" => Some(Weekday::Sat),
        "sun" => Some(Weekday::Sun),
        _ => None,
    }
}

/// Local now helper for callers that do not have a clock abstraction.
pub fn local_now() -> DateTime<Local> {
    Local::now()
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, TimeZone, Utc};

    use super::*;

    fn reminder(schedule: ReminderSchedule) -> Reminder {
        let now = Utc.with_ymd_and_hms(2026, 12, 23, 0, 0, 0).unwrap();
        Reminder {
            id: ReminderId::new(),
            title: "Check in".to_owned(),
            notes: String::new(),
            schedule,
            time_minute: 8 * 60,
            enabled: true,
            target_module: None,
            last_notified_on: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn at(date: NaiveDate, hour: u32, minute: u32) -> chrono::NaiveDateTime {
        date.and_hms_opt(hour, minute, 0).expect("valid time")
    }

    #[test]
    fn daily_and_weekly_reminders_use_local_weekday_and_time() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let daily = reminder(ReminderSchedule::Daily);
        assert!(daily.is_due_at(at(date, 8, 0)));
        assert!(daily.is_due_at(at(date, 9, 30)));
        assert!(!daily.is_due_at(at(date, 7, 59)));

        let weekly = reminder(ReminderSchedule::Weekly {
            weekdays: vec![date.weekday()],
        });
        assert!(weekly.occurs_on(date));
        assert!(!weekly.occurs_on(date + chrono::Duration::days(1)));
        assert!(!weekly.is_due_at(at(date + chrono::Duration::days(1), 9, 0)));
    }

    #[test]
    fn monthly_reminders_clamp_to_the_last_day() {
        let february = NaiveDate::from_ymd_opt(2026, 2, 28).unwrap();
        let monthly = reminder(ReminderSchedule::Monthly { day: 31 });
        assert!(monthly.occurs_on(february));
        assert!(!monthly.occurs_on(february + chrono::Duration::days(1)));
    }

    #[test]
    fn one_time_reminders_become_overdue_and_do_not_repeat_after_completion_day() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
        let once = reminder(ReminderSchedule::Once { date });
        assert!(once.occurs_on(date));
        assert!(!once.is_overdue_on(date));
        let next = date + chrono::Duration::days(1);
        assert!(once.is_overdue_on(next));
        assert!(once.occurs_on(next));
        assert_eq!(
            once.next_due_after(date - chrono::Duration::days(1)),
            Some(date)
        );
        assert_eq!(once.next_due_after(date), None);
    }

    #[test]
    fn weekly_next_due_skips_to_the_selected_weekday() {
        let friday = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let weekly = reminder(ReminderSchedule::Weekly {
            weekdays: vec![Weekday::Mon],
        });
        let next = weekly.next_due_after(friday).expect("next Monday");
        assert_eq!(next.weekday(), Weekday::Mon);
        assert!(next > friday);
    }
}
