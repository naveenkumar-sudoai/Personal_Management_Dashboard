//! Pure calendar arithmetic used by tasks and storage filters.

use chrono::{Datelike, Days, Months, NaiveDate};

use crate::models::TaskRecurrence;

/// Return the Monday and Sunday dates of the calendar week containing `reference`.
///
/// Planning's "This week" view and task counters use this same definition.
pub fn calendar_week_bounds(reference: NaiveDate) -> (NaiveDate, NaiveDate) {
    let days_since_monday = reference.weekday().num_days_from_monday() as u64;
    let start = reference
        .checked_sub_days(Days::new(days_since_monday))
        .unwrap_or(reference);
    let end = start.checked_add_days(Days::new(6)).unwrap_or(start);
    (start, end)
}

/// Compute the next due date for a repeating task.
///
/// The result is always strictly after both `current` and the completion
/// reference date. This prevents completing an overdue weekly task from
/// immediately producing another overdue instance due today.
///
/// Monthly recurrence advances from the current occurrence by whole months and
/// clamps to the last valid day of short months (for example, 31 January ->
/// 28 February). There is no separate "series anchor" yet, so a series can shift
/// to the 28th after February. The behavior is documented in the task README
/// and tracked as a future refinement rather than hidden from users.
pub fn next_due_date(
    current: NaiveDate,
    recurrence: TaskRecurrence,
    reference: NaiveDate,
) -> Option<NaiveDate> {
    match recurrence {
        TaskRecurrence::None => None,
        TaskRecurrence::Daily => {
            let days = if reference < current {
                1
            } else {
                (reference - current).num_days() + 1
            };
            current.checked_add_days(Days::new(u64::try_from(days).ok()?))
        }
        TaskRecurrence::Weekly => {
            let weeks = if reference < current {
                1
            } else {
                (reference - current).num_days() / 7 + 1
            };
            let days = weeks.checked_mul(7)?;
            current.checked_add_days(Days::new(u64::try_from(days).ok()?))
        }
        TaskRecurrence::Monthly => {
            if reference < current {
                return current.checked_add_months(Months::new(1));
            }

            let month_difference = i64::from(reference.year() - current.year()) * 12
                + i64::from(reference.month() as i32 - current.month() as i32);
            let mut months = month_difference.max(1);
            let mut candidate =
                current.checked_add_months(Months::new(u32::try_from(months).ok()?))?;
            if candidate <= reference {
                months += 1;
                candidate = current.checked_add_months(Months::new(u32::try_from(months).ok()?))?;
            }
            Some(candidate)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("valid date")
    }

    #[test]
    fn week_is_monday_through_sunday() {
        let wednesday = date(2026, 12, 23);
        assert_eq!(
            calendar_week_bounds(wednesday),
            (date(2026, 12, 21), date(2026, 12, 27))
        );
        assert_eq!(
            calendar_week_bounds(date(2026, 12, 21)),
            (date(2026, 12, 21), date(2026, 12, 27))
        );
        assert_eq!(
            calendar_week_bounds(date(2026, 12, 27)),
            (date(2026, 12, 21), date(2026, 12, 27))
        );
    }

    #[test]
    fn daily_recurrence_moves_after_completion_day() {
        let today = date(2026, 12, 23);
        assert_eq!(
            next_due_date(today, TaskRecurrence::Daily, today),
            Some(date(2026, 12, 24))
        );
        assert_eq!(
            next_due_date(date(2026, 12, 20), TaskRecurrence::Daily, today),
            Some(date(2026, 12, 24))
        );
        assert_eq!(
            next_due_date(date(2027, 1, 2), TaskRecurrence::Daily, today),
            Some(date(2027, 1, 3))
        );
    }

    #[test]
    fn weekly_recurrence_does_not_immediately_repeat_today() {
        let today = date(2026, 12, 23);
        assert_eq!(
            next_due_date(date(2026, 12, 16), TaskRecurrence::Weekly, today),
            Some(date(2026, 12, 30))
        );
        assert_eq!(
            next_due_date(today, TaskRecurrence::Weekly, today),
            Some(date(2026, 12, 30))
        );
        assert_eq!(
            next_due_date(date(2027, 1, 2), TaskRecurrence::Weekly, today),
            Some(date(2027, 1, 9))
        );
    }

    #[test]
    fn monthly_recurrence_skips_past_instances() {
        let today = date(2026, 12, 23);
        // The next occurrence must be strictly after today.
        assert_eq!(
            next_due_date(date(2026, 11, 23), TaskRecurrence::Monthly, today),
            Some(date(2027, 1, 23))
        );
        assert_eq!(
            next_due_date(date(2026, 10, 23), TaskRecurrence::Monthly, today),
            Some(date(2027, 1, 23))
        );
        assert_eq!(
            next_due_date(date(2026, 12, 23), TaskRecurrence::Monthly, today),
            Some(date(2027, 1, 23))
        );
        assert_eq!(
            next_due_date(date(2027, 1, 31), TaskRecurrence::Monthly, today),
            Some(date(2027, 2, 28))
        );
    }

    #[test]
    fn non_recurring_dates_have_no_next_occurrence() {
        assert_eq!(
            next_due_date(date(2026, 12, 23), TaskRecurrence::None, date(2026, 12, 23)),
            None
        );
    }
}
