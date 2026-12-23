//! Reminder CRUD, due metadata and completion logs over SQLite.

use chrono::{Datelike, NaiveDate, TimeZone, Utc};
use pcc_life::{ReminderDraft, ReminderLogDraft, ReminderSchedule, ReminderService};
use pcc_storage::{Database, SqliteReminderRepository};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

#[test]
fn reminders_round_trip_schedules_notifications_and_completions() {
    let database = Database::open_in_memory().expect("open database");
    let service = ReminderService::new(SqliteReminderRepository::new(database));
    let today = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();

    let weekly = service
        .create_reminder(
            ReminderDraft {
                title: "Did you do yoga?".to_owned(),
                notes: "Morning routine".to_owned(),
                schedule: ReminderSchedule::Weekly {
                    weekdays: vec![today.weekday(), chrono::Weekday::Fri],
                },
                time_minute: 8 * 60,
                enabled: true,
                target_module: Some("wellness".to_owned()),
            },
            now(),
        )
        .expect("weekly reminder");
    assert_eq!(weekly.title, "Did you do yoga?");
    assert_eq!(weekly.target_module.as_deref(), Some("wellness"));
    assert_eq!(service.reminders().expect("list").len(), 1);

    let marked = service
        .mark_notified(weekly.id, today, now())
        .expect("mark notified");
    assert_eq!(marked.last_notified_on, Some(today));
    let disabled = service
        .set_enabled(weekly.id, false, now())
        .expect("disable");
    assert!(!disabled.enabled);
    let updated = service
        .update_reminder(
            weekly.id,
            ReminderDraft {
                title: "Yoga check-in".to_owned(),
                notes: "Before breakfast".to_owned(),
                schedule: ReminderSchedule::Daily,
                time_minute: 7 * 60 + 30,
                enabled: true,
                target_module: Some("wellness".to_owned()),
            },
            now(),
        )
        .expect("update");
    assert_eq!(updated.title, "Yoga check-in");
    assert!(matches!(updated.schedule, ReminderSchedule::Daily));

    let log = service
        .log_completion(
            weekly.id,
            ReminderLogDraft {
                log_date: today,
                note: "done".to_owned(),
            },
            now(),
        )
        .expect("log");
    assert_eq!(log.note, "done");
    assert_eq!(
        service
            .log_completion(
                weekly.id,
                ReminderLogDraft {
                    log_date: today,
                    note: "done again".to_owned(),
                },
                now(),
            )
            .expect("update log")
            .id,
        log.id,
        "one completion per reminder and date"
    );
    assert_eq!(service.logs_on(today).expect("logs on date").len(), 1);
    assert!(
        service
            .completion(weekly.id, today)
            .expect("completion")
            .is_some()
    );
    service
        .clear_completion(weekly.id, today)
        .expect("clear completion");
    assert!(
        service
            .completion(weekly.id, today)
            .expect("completion")
            .is_none()
    );

    let once = service
        .create_reminder(
            ReminderDraft {
                title: "Journal today".to_owned(),
                notes: String::new(),
                schedule: ReminderSchedule::Once { date: today },
                time_minute: 20 * 60,
                enabled: true,
                target_module: Some("journal".to_owned()),
            },
            now(),
        )
        .expect("one-time reminder");
    assert!(matches!(once.schedule, ReminderSchedule::Once { .. }));
    let monthly = service
        .create_reminder(
            ReminderDraft {
                title: "Monthly review".to_owned(),
                notes: String::new(),
                schedule: ReminderSchedule::Monthly { day: 31 },
                time_minute: 18 * 60,
                enabled: true,
                target_module: None,
            },
            now(),
        )
        .expect("monthly reminder");
    assert!(matches!(
        monthly.schedule,
        ReminderSchedule::Monthly { day: 31 }
    ));
    assert_eq!(service.reminders().expect("list").len(), 3);

    service.delete_reminder(weekly.id).expect("delete");
    assert!(service.reminder(weekly.id).expect("lookup").is_none());
}
