//! End-to-end calendar event CRUD and recurrence expansion over SQLite.

use chrono::{NaiveDate, TimeZone, Utc};
use pcc_life::{CalendarEventDraft, CalendarRecurrence, CalendarService};
use pcc_storage::{Database, SqliteCalendarRepository};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn calendar() -> CalendarService<SqliteCalendarRepository> {
    let database = Database::open_in_memory().expect("open database");
    CalendarService::new(SqliteCalendarRepository::new(database))
}

#[test]
fn calendar_events_round_trip_and_expand_recurrence() {
    let events = calendar();
    let event = events
        .create_event(
            CalendarEventDraft {
                title: "Standup".to_owned(),
                notes: "Team sync".to_owned(),
                location: "Desk".to_owned(),
                event_date: NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
                start_minute: Some(9 * 60),
                end_minute: Some(9 * 60 + 30),
                recurrence: CalendarRecurrence::Daily,
                recurrence_end_date: Some(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()),
                reminder_minutes_before: Some(10),
            },
            now(),
        )
        .expect("create event");
    assert_eq!(event.title, "Standup");
    assert_eq!(event.start_minute, Some(540));
    assert_eq!(event.end_minute, Some(570));
    assert_eq!(event.reminder_minutes_before, Some(10));

    let occurrences = events
        .occurrences_between(
            NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 25).unwrap(),
        )
        .expect("occurrences");
    assert_eq!(occurrences.len(), 2);
    assert_eq!(
        occurrences[0].date,
        NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()
    );
    assert_eq!(
        occurrences[1].date,
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()
    );

    let updated = events
        .update_event(
            event.id,
            CalendarEventDraft {
                title: "Standup (moved)".to_owned(),
                notes: String::new(),
                location: "Room A".to_owned(),
                event_date: NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
                start_minute: None,
                end_minute: None,
                recurrence: CalendarRecurrence::None,
                recurrence_end_date: None,
                reminder_minutes_before: None,
            },
            now(),
        )
        .expect("update event");
    assert_eq!(updated.title, "Standup (moved)");
    assert_eq!(updated.start_minute, None);
    assert_eq!(
        events
            .occurrences_on(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap())
            .expect("no recurrence")
            .len(),
        0
    );

    events.delete_event(event.id).expect("delete event");
    assert!(events.event(event.id).expect("lookup").is_none());
}

#[test]
fn invalid_event_times_are_rejected() {
    let events = calendar();
    let result = events.create_event(
        CalendarEventDraft {
            title: "Bad time".to_owned(),
            notes: String::new(),
            location: String::new(),
            event_date: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
            start_minute: Some(600),
            end_minute: Some(500),
            recurrence: CalendarRecurrence::None,
            recurrence_end_date: None,
            reminder_minutes_before: None,
        },
        now(),
    );
    assert!(result.is_err());
    assert!(events.events().expect("events").is_empty());
}
