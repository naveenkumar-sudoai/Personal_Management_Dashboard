//! Local calendar events, recurrence expansion and day occurrences.

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, Utc};
use pcc_core::{PccError, Result};
use serde::{Deserialize, Serialize};

use crate::ids::CalendarEventId;

/// Maximum event title length.
pub const MAX_EVENT_TITLE_CHARS: usize = 200;
/// Maximum event notes length.
pub const MAX_EVENT_NOTES_CHARS: usize = 20_000;
/// Maximum event location length.
pub const MAX_EVENT_LOCATION_CHARS: usize = 300;
/// Maximum reminder lead time (seven days).
pub const MAX_REMINDER_MINUTES: u16 = 7 * 24 * 60;

/// Recurrence rule for a calendar event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalendarRecurrence {
    /// One occurrence.
    #[default]
    None,
    /// Every day.
    Daily,
    /// Every seven days.
    Weekly,
    /// Every month on the same day, clamped at month end.
    Monthly,
}

impl CalendarRecurrence {
    /// Every rule in display order.
    pub const ALL: [Self; 4] = [Self::None, Self::Daily, Self::Weekly, Self::Monthly];

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Does not repeat",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
        }
    }

    /// Stable database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Daily => "daily",
            Self::Weekly => "weekly",
            Self::Monthly => "monthly",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "none" => Some(Self::None),
            "daily" => Some(Self::Daily),
            "weekly" => Some(Self::Weekly),
            "monthly" => Some(Self::Monthly),
            _ => None,
        }
    }

    /// Whether this event repeats.
    pub fn is_recurring(self) -> bool {
        self != Self::None
    }
}

/// A local calendar event.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    /// Identifier.
    pub id: CalendarEventId,
    /// Required title.
    pub title: String,
    /// Optional plain-text notes.
    pub notes: String,
    /// Optional location.
    pub location: String,
    /// First occurrence date.
    pub event_date: NaiveDate,
    /// Start time as minutes from midnight, or `None` for an all-day event.
    pub start_minute: Option<u16>,
    /// End time as minutes from midnight, or `None` for an all-day event.
    pub end_minute: Option<u16>,
    /// Recurrence rule.
    pub recurrence: CalendarRecurrence,
    /// Last date on which a recurring event may occur.
    pub recurrence_end_date: Option<NaiveDate>,
    /// Minutes before a timed occurrence to show an in-app reminder.
    pub reminder_minutes_before: Option<u16>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// User-entered event fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEventDraft {
    /// Required title.
    pub title: String,
    /// Optional notes.
    pub notes: String,
    /// Optional location.
    pub location: String,
    /// Base date.
    pub event_date: NaiveDate,
    /// Start minute, if timed.
    pub start_minute: Option<u16>,
    /// End minute, if timed.
    pub end_minute: Option<u16>,
    /// Recurrence rule.
    pub recurrence: CalendarRecurrence,
    /// Optional end date for recurrence.
    pub recurrence_end_date: Option<NaiveDate>,
    /// Minutes before a timed occurrence to show an in-app reminder.
    pub reminder_minutes_before: Option<u16>,
}

impl CalendarEventDraft {
    /// Start a new all-day draft on a date.
    pub fn new(date: NaiveDate) -> Self {
        Self {
            title: String::new(),
            notes: String::new(),
            location: String::new(),
            event_date: date,
            start_minute: None,
            end_minute: None,
            recurrence: CalendarRecurrence::None,
            recurrence_end_date: None,
            reminder_minutes_before: None,
        }
    }
}

/// One expanded occurrence of a calendar event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarOccurrence {
    /// Base event.
    pub event: CalendarEvent,
    /// Date of this occurrence.
    pub date: NaiveDate,
}

impl CalendarOccurrence {
    /// Local wall-clock start time for a timed occurrence.
    pub fn start_local_naive(&self) -> Option<NaiveDateTime> {
        let minute = self.event.start_minute?;
        self.date
            .and_hms_opt(u32::from(minute / 60), u32::from(minute % 60), 0)
    }

    /// Local wall-clock reminder time for this occurrence.
    pub fn reminder_local_naive(&self) -> Option<NaiveDateTime> {
        self.start_local_naive()?
            .checked_sub_signed(Duration::minutes(i64::from(
                self.event.reminder_minutes_before?,
            )))
    }

    /// Whether a reminder for this occurrence is due at a local wall-clock time.
    ///
    /// A two-minute grace window catches the first scheduler tick after the
    /// reminder time without re-notifying long after the event has begun.
    pub fn reminder_is_due(&self, now: NaiveDateTime) -> bool {
        let (Some(reminder), Some(start)) = (self.reminder_local_naive(), self.start_local_naive())
        else {
            return false;
        };
        now >= reminder && now <= start + Duration::minutes(2)
    }
}

/// Persistence operations for calendar events.
pub trait CalendarRepository: Send + Sync {
    /// All base events.
    fn events(&self) -> Result<Vec<CalendarEvent>>;
    /// Look up one base event.
    fn event(&self, id: CalendarEventId) -> Result<Option<CalendarEvent>>;
    /// Insert or update an event.
    fn save_event(&self, event: &CalendarEvent) -> Result<()>;
    /// Delete an event.
    fn delete_event(&self, id: CalendarEventId) -> Result<()>;
}

/// Calendar validation, persistence and recurrence operations.
#[derive(Clone, Debug)]
pub struct CalendarService<R> {
    repository: R,
}

impl<R: CalendarRepository> CalendarService<R> {
    /// Wrap a calendar repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// All base events.
    pub fn events(&self) -> Result<Vec<CalendarEvent>> {
        self.repository.events()
    }

    /// Look up one event.
    pub fn event(&self, id: CalendarEventId) -> Result<Option<CalendarEvent>> {
        self.repository.event(id)
    }

    /// Create an event.
    pub fn create_event(
        &self,
        draft: CalendarEventDraft,
        now: DateTime<Utc>,
    ) -> Result<CalendarEvent> {
        let draft = normalize_draft(draft)?;
        let event = CalendarEvent {
            id: CalendarEventId::new(),
            title: draft.title,
            notes: draft.notes,
            location: draft.location,
            event_date: draft.event_date,
            start_minute: draft.start_minute,
            end_minute: draft.end_minute,
            recurrence: draft.recurrence,
            recurrence_end_date: draft.recurrence_end_date,
            reminder_minutes_before: draft.reminder_minutes_before,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_event(&event)?;
        Ok(event)
    }

    /// Update an event's fields.
    pub fn update_event(
        &self,
        id: CalendarEventId,
        draft: CalendarEventDraft,
        now: DateTime<Utc>,
    ) -> Result<CalendarEvent> {
        let draft = normalize_draft(draft)?;
        let existing = self
            .repository
            .event(id)?
            .ok_or_else(|| PccError::not_found("That calendar event no longer exists."))?;
        let updated = CalendarEvent {
            title: draft.title,
            notes: draft.notes,
            location: draft.location,
            event_date: draft.event_date,
            start_minute: draft.start_minute,
            end_minute: draft.end_minute,
            recurrence: draft.recurrence,
            recurrence_end_date: draft.recurrence_end_date,
            reminder_minutes_before: draft.reminder_minutes_before,
            updated_at: now,
            ..existing
        };
        self.repository.save_event(&updated)?;
        Ok(updated)
    }

    /// Delete an event.
    pub fn delete_event(&self, id: CalendarEventId) -> Result<()> {
        self.repository.delete_event(id)
    }

    /// Expand all events into occurrence rows inside an inclusive date range.
    pub fn occurrences_between(
        &self,
        range_start: NaiveDate,
        range_end: NaiveDate,
    ) -> Result<Vec<CalendarOccurrence>> {
        if range_end < range_start {
            return Ok(Vec::new());
        }
        let mut by_date: BTreeMap<NaiveDate, Vec<CalendarOccurrence>> = BTreeMap::new();
        for event in self.repository.events()? {
            if event.event_date > range_end {
                continue;
            }
            if let Some(recurrence_end) = event.recurrence_end_date
                && recurrence_end < range_start
            {
                continue;
            }
            for date in occurrence_dates(&event, range_start, range_end) {
                by_date.entry(date).or_default().push(CalendarOccurrence {
                    event: event.clone(),
                    date,
                });
            }
        }
        let mut occurrences = Vec::new();
        for (_, mut rows) in by_date {
            rows.sort_by(|left, right| {
                left.event
                    .start_minute
                    .cmp(&right.event.start_minute)
                    .then_with(|| left.event.title.cmp(&right.event.title))
            });
            occurrences.extend(rows);
        }
        Ok(occurrences)
    }

    /// Events occurring on one date.
    pub fn occurrences_on(&self, date: NaiveDate) -> Result<Vec<CalendarOccurrence>> {
        self.occurrences_between(date, date)
    }
}

fn normalize_draft(mut draft: CalendarEventDraft) -> Result<CalendarEventDraft> {
    draft.title = draft.title.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    draft.location = draft.location.trim().to_owned();
    if draft.title.is_empty() {
        return Err(PccError::validation("A calendar event needs a title."));
    }
    if draft.title.chars().count() > MAX_EVENT_TITLE_CHARS {
        return Err(PccError::validation(format!(
            "Event titles must be {MAX_EVENT_TITLE_CHARS} characters or fewer."
        )));
    }
    if draft.notes.chars().count() > MAX_EVENT_NOTES_CHARS {
        return Err(PccError::validation(format!(
            "Event notes must be {MAX_EVENT_NOTES_CHARS} characters or fewer."
        )));
    }
    if draft.location.chars().count() > MAX_EVENT_LOCATION_CHARS {
        return Err(PccError::validation(format!(
            "Event locations must be {MAX_EVENT_LOCATION_CHARS} characters or fewer."
        )));
    }
    match (draft.start_minute, draft.end_minute) {
        (None, None) => {}
        (Some(start), Some(end)) => {
            if start >= 1440 || end > 1440 || start >= end {
                return Err(PccError::validation(
                    "Use a start time before the end time, or leave both empty for an all-day event.",
                ));
            }
        }
        _ => {
            return Err(PccError::validation(
                "Set both start and end times, or leave both empty for an all-day event.",
            ));
        }
    }
    if draft.recurrence == CalendarRecurrence::None {
        draft.recurrence_end_date = None;
    } else if let Some(end) = draft.recurrence_end_date
        && end < draft.event_date
    {
        return Err(PccError::validation(
            "The recurrence end date cannot be before the event date.",
        ));
    }
    if let Some(reminder) = draft.reminder_minutes_before {
        if draft.start_minute.is_none() {
            return Err(PccError::validation(
                "Reminders need a start time. Add times or remove the reminder.",
            ));
        }
        if reminder > MAX_REMINDER_MINUTES {
            return Err(PccError::validation(
                "Reminder lead time must be seven days or less.",
            ));
        }
    }
    Ok(draft)
}

fn occurrence_dates(
    event: &CalendarEvent,
    range_start: NaiveDate,
    range_end: NaiveDate,
) -> Vec<NaiveDate> {
    let last_allowed = match event.recurrence_end_date {
        Some(end) if end < range_end => end,
        _ => range_end,
    };
    if event.event_date > last_allowed {
        return Vec::new();
    }
    match event.recurrence {
        CalendarRecurrence::None => {
            if event.event_date >= range_start {
                vec![event.event_date]
            } else {
                Vec::new()
            }
        }
        CalendarRecurrence::Daily => {
            let skip = (range_start - event.event_date).num_days().max(0);
            collect_daily(event.event_date, skip, 1, last_allowed)
        }
        CalendarRecurrence::Weekly => {
            let elapsed = (range_start - event.event_date).num_days().max(0);
            let skip = (elapsed + 6) / 7;
            collect_daily(event.event_date, skip, 7, last_allowed)
        }
        CalendarRecurrence::Monthly => collect_monthly(event.event_date, range_start, last_allowed),
    }
}

fn collect_daily(base: NaiveDate, start_index: i64, step: i64, last: NaiveDate) -> Vec<NaiveDate> {
    let mut dates = Vec::new();
    let mut index = start_index;
    while let Some(date) = base.checked_add_signed(Duration::days(index.saturating_mul(step))) {
        if date > last {
            break;
        }
        if date >= base {
            dates.push(date);
        }
        index += 1;
    }
    dates
}

fn collect_monthly(base: NaiveDate, range_start: NaiveDate, last: NaiveDate) -> Vec<NaiveDate> {
    let mut dates = Vec::new();
    let start_month = month_index(range_start);
    let base_month = month_index(base);
    let mut index = (start_month - base_month).max(0);
    while let Some(date) = anchored_month(base, index) {
        if date > last {
            break;
        }
        if date >= range_start {
            dates.push(date);
        }
        index += 1;
    }
    dates
}

fn month_index(date: NaiveDate) -> i32 {
    date.year() * 12 + date.month0() as i32
}

fn anchored_month(base: NaiveDate, month_offset: i32) -> Option<NaiveDate> {
    let total = month_index(base).checked_add(month_offset)?;
    let year = total.div_euclid(12);
    let month = (total.rem_euclid(12) + 1) as u32;
    let day = base.day().min(days_in_month(year, month));
    NaiveDate::from_ymd_opt(year, month, day)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)
        .and_then(|first_next| first_next.pred_opt())
        .map(|last| last.day())
        .unwrap_or(28)
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn at(date: NaiveDate) -> CalendarEvent {
        CalendarEvent {
            id: CalendarEventId::new(),
            title: "Event".to_owned(),
            notes: String::new(),
            location: String::new(),
            event_date: date,
            start_minute: None,
            end_minute: None,
            recurrence: CalendarRecurrence::None,
            recurrence_end_date: None,
            reminder_minutes_before: None,
            created_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap(),
        }
    }

    #[test]
    fn daily_and_weekly_occurrences_are_bounded() {
        let mut event = at(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        event.recurrence = CalendarRecurrence::Daily;
        assert_eq!(
            occurrence_dates(
                &event,
                NaiveDate::from_ymd_opt(2026, 1, 3).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 5).unwrap()
            ),
            vec![
                NaiveDate::from_ymd_opt(2026, 1, 3).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 4).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
            ]
        );
        event.recurrence = CalendarRecurrence::Weekly;
        assert_eq!(
            occurrence_dates(
                &event,
                NaiveDate::from_ymd_opt(2026, 1, 2).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 20).unwrap()
            ),
            vec![
                NaiveDate::from_ymd_opt(2026, 1, 8).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            ]
        );
    }

    #[test]
    fn monthly_occurrences_clamp_at_month_end() {
        let event = CalendarEvent {
            recurrence: CalendarRecurrence::Monthly,
            ..at(NaiveDate::from_ymd_opt(2026, 1, 31).unwrap())
        };
        assert_eq!(
            occurrence_dates(
                &event,
                NaiveDate::from_ymd_opt(2026, 2, 1).unwrap(),
                NaiveDate::from_ymd_opt(2026, 4, 30).unwrap()
            ),
            vec![
                NaiveDate::from_ymd_opt(2026, 2, 28).unwrap(),
                NaiveDate::from_ymd_opt(2026, 3, 31).unwrap(),
                NaiveDate::from_ymd_opt(2026, 4, 30).unwrap(),
            ]
        );
    }

    #[test]
    fn reminder_window_uses_occurrence_date_and_lead_time() {
        let mut event = at(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap());
        event.start_minute = Some(9 * 60 + 30);
        event.end_minute = Some(10 * 60);
        event.reminder_minutes_before = Some(15);
        let occurrence = CalendarOccurrence {
            event,
            date: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
        };
        assert_eq!(
            occurrence.start_local_naive(),
            NaiveDate::from_ymd_opt(2026, 12, 24)
                .unwrap()
                .and_hms_opt(9, 30, 0)
        );
        assert_eq!(
            occurrence.reminder_local_naive(),
            NaiveDate::from_ymd_opt(2026, 12, 24)
                .unwrap()
                .and_hms_opt(9, 15, 0)
        );
        let at_reminder = NaiveDate::from_ymd_opt(2026, 12, 24)
            .unwrap()
            .and_hms_opt(9, 15, 0)
            .unwrap();
        assert!(occurrence.reminder_is_due(at_reminder));
        assert!(!occurrence.reminder_is_due(at_reminder - Duration::minutes(1)));
    }

    #[test]
    fn reminders_require_times_and_a_bounded_lead() {
        let mut draft = CalendarEventDraft::new(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        draft.title = "Reminder".to_owned();
        draft.reminder_minutes_before = Some(10);
        assert!(normalize_draft(draft.clone()).is_err());
        draft.start_minute = Some(540);
        draft.end_minute = Some(600);
        assert!(normalize_draft(draft.clone()).is_ok());
        draft.reminder_minutes_before = Some(MAX_REMINDER_MINUTES + 1);
        assert!(normalize_draft(draft).is_err());
    }

    #[test]
    fn validation_requires_consistent_times_and_recurrence_end() {
        let mut draft = CalendarEventDraft::new(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        draft.title = "Appointment".to_owned();
        draft.start_minute = Some(600);
        assert!(normalize_draft(draft.clone()).is_err());
        draft.end_minute = Some(540);
        assert!(normalize_draft(draft.clone()).is_err());
        draft.end_minute = Some(660);
        draft.recurrence = CalendarRecurrence::Weekly;
        draft.recurrence_end_date = Some(NaiveDate::from_ymd_opt(2025, 12, 31).unwrap());
        assert!(normalize_draft(draft).is_err());
    }
}
