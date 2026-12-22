//! Wellness routines, schedules, completion history and cascade over SQLite.

use chrono::{Datelike, NaiveDate, TimeZone, Utc, Weekday};
use pcc_life::{RoutineDraft, RoutineSchedule, WellnessFilter, WellnessService};
use pcc_storage::{Database, SqliteWellnessRepository};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn wellness() -> WellnessService<SqliteWellnessRepository> {
    let database = Database::open_in_memory().expect("open database");
    WellnessService::new(SqliteWellnessRepository::new(database))
}

#[test]
fn routines_schedules_and_history_round_trip() {
    let wellness = wellness();
    let daily = wellness
        .create_routine(
            RoutineDraft {
                name: "Stretch".to_owned(),
                description: "Five minutes".to_owned(),
                schedule: RoutineSchedule::Daily,
                weekdays: vec![],
                notes: "Neck and shoulders".to_owned(),
            },
            now(),
        )
        .expect("create daily routine");
    let weekly = wellness
        .create_routine(
            RoutineDraft {
                name: "Long walk".to_owned(),
                description: String::new(),
                schedule: RoutineSchedule::Weekly,
                weekdays: vec![Weekday::Mon, Weekday::Wed, Weekday::Fri],
                notes: String::new(),
            },
            now(),
        )
        .expect("create weekly routine");
    assert!(daily.is_due(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()));
    assert!(!weekly.is_due(NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()));
    assert!(weekly.is_due(NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()));

    let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    wellness
        .set_completed(daily.id, date, true, "Felt good", now())
        .expect("complete routine");
    assert_eq!(wellness.logs(daily.id).expect("logs").len(), 1);
    wellness
        .set_completed(daily.id, date, true, "Felt great", now())
        .expect("update completion");
    let log = wellness
        .log_for(daily.id, date)
        .expect("log")
        .expect("completed");
    assert_eq!(log.note, "Felt great");
    assert_eq!(wellness.logs_on(date).expect("daily logs").len(), 1);
    wellness
        .set_completed(daily.id, date, false, "", now())
        .expect("uncomplete");
    assert!(wellness.log_for(daily.id, date).expect("lookup").is_none());

    let filtered = wellness
        .routines(&WellnessFilter {
            search: "walk".to_owned(),
            include_archived: false,
        })
        .expect("filter");
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].name, "Long walk");
    wellness
        .set_archived(weekly.id, true, now())
        .expect("archive");
    assert!(wednesday_matches(weekly.schedule));
    assert!(
        wellness
            .routines(&WellnessFilter::default())
            .expect("default filter")
            .iter()
            .all(|routine| routine.id != weekly.id)
    );

    wellness
        .set_completed(daily.id, date, true, "", now())
        .expect("complete before delete");
    wellness.delete_routine(daily.id).expect("delete routine");
    assert!(wellness.routine(daily.id).expect("lookup").is_none());
    assert!(wellness.logs(daily.id).expect("logs").is_empty());
}

#[test]
fn weekly_schedule_requires_days() {
    let wellness = wellness();
    assert!(
        wellness
            .create_routine(
                RoutineDraft {
                    name: "Weekly".to_owned(),
                    schedule: RoutineSchedule::Weekly,
                    ..RoutineDraft::new()
                },
                now(),
            )
            .is_err()
    );
}

fn wednesday_matches(schedule: RoutineSchedule) -> bool {
    let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    schedule == RoutineSchedule::Weekly && date.weekday() == Weekday::Wed
}
