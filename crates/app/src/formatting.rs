//! Human-friendly date and text formatting for the desktop UI.

use chrono::{Datelike, NaiveDate};

/// Describe a due date relative to the local reference date.
///
/// Returns the label and whether the date is overdue. Completed views should
/// avoid calling this helper for the overdue flag.
pub(crate) fn due_text(date: NaiveDate, today: NaiveDate) -> (String, bool) {
    if date < today {
        return (format!("Overdue · {}", short_date(date, today)), true);
    }
    if date == today {
        return ("Today".to_owned(), false);
    }
    if date == today.succ_opt().unwrap_or(today) {
        return ("Tomorrow".to_owned(), false);
    }
    (short_date(date, today), false)
}

fn short_date(date: NaiveDate, reference: NaiveDate) -> String {
    if date.year() == reference.year() {
        date.format("%a %d %b").to_string()
    } else {
        date.format("%d %b %Y").to_string()
    }
}

/// Long date used in Home's heading.
pub(crate) fn long_local_date(date: NaiveDate) -> String {
    date.format("%A, %d %B %Y").to_string()
}

/// Date and local time for completion and activity metadata.
pub(crate) fn local_timestamp(timestamp: chrono::DateTime<chrono::Utc>) -> String {
    timestamp
        .with_timezone(&chrono::Local)
        .format("%d %b %Y, %H:%M")
        .to_string()
}

/// Compact count label with simple pluralisation.
pub(crate) fn count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("1 {singular}")
    } else {
        format!("{count} {plural}")
    }
}
