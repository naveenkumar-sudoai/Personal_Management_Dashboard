//! Saved task view create, list, update and delete over SQLite.

use chrono::{TimeZone, Utc};
use pcc_storage::{Database, SqliteTaskRepository};
use pcc_tasks::{SavedTaskViewDraft, SavedTaskViewKind, TaskPriority, TaskService};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn tasks() -> TaskService<SqliteTaskRepository> {
    let database = Database::open_in_memory().expect("open database");
    TaskService::new(SqliteTaskRepository::new(database))
}

#[test]
fn saved_views_round_trip_filters_and_delete() {
    let tasks = tasks();
    let inbox = tasks.default_list().expect("inbox");
    let category = tasks.create_category("Work", now()).expect("category");
    let list = tasks
        .create_list("Deep work", "#2DD4BF", now())
        .expect("list");
    let view = tasks
        .create_saved_view(
            SavedTaskViewDraft {
                name: "High priority this week".to_owned(),
                kind: SavedTaskViewKind::ThisWeek,
                list_id: Some(inbox.id),
                search: "report".to_owned(),
                category_id: Some(category.id),
                priority: Some(TaskPriority::High),
                tag: Some("#work".to_owned()),
            },
            now(),
        )
        .expect("saved view");
    let filter = view.filter();
    assert_eq!(filter.status, pcc_tasks::TaskStatusFilter::Open);
    assert_eq!(filter.due, pcc_tasks::DueFilter::ThisWeek);
    assert!(filter.list_id.is_none(), "non-list views drop list_id");
    assert_eq!(filter.category_id, Some(category.id));
    assert_eq!(filter.priority, Some(TaskPriority::High));
    assert_eq!(filter.tag.as_deref(), Some("work"));
    let listed = tasks.saved_views().expect("views");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].name, "High priority this week");

    let list_view = tasks
        .create_saved_view(
            SavedTaskViewDraft {
                name: "Deep work".to_owned(),
                kind: SavedTaskViewKind::List,
                list_id: Some(list.id),
                search: String::new(),
                category_id: None,
                priority: None,
                tag: None,
            },
            now(),
        )
        .expect("list view");
    assert_eq!(list_view.filter().list_id, Some(list.id));

    let updated = tasks
        .update_saved_view(
            view.id,
            SavedTaskViewDraft {
                name: "High priority today".to_owned(),
                kind: SavedTaskViewKind::Today,
                list_id: None,
                search: String::new(),
                category_id: None,
                priority: Some(TaskPriority::Urgent),
                tag: None,
            },
            now(),
        )
        .expect("update view");
    assert_eq!(updated.name, "High priority today");
    assert_eq!(updated.filter().due, pcc_tasks::DueFilter::Today);

    tasks.delete_saved_view(view.id).expect("delete view");
    assert_eq!(tasks.saved_views().expect("views").len(), 1);
    assert!(
        tasks
            .create_saved_view(
                SavedTaskViewDraft {
                    name: "Broken".to_owned(),
                    kind: SavedTaskViewKind::List,
                    list_id: None,
                    search: String::new(),
                    category_id: None,
                    priority: None,
                    tag: None,
                },
                now(),
            )
            .is_err()
    );
}
