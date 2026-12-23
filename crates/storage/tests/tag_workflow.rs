use chrono::{TimeZone, Utc};
use pcc_life::{JournalEntryDraft, JournalService};
use pcc_storage::{Database, SqliteJournalRepository, SqliteTaskRepository};
use pcc_tasks::{TaskDraft, TaskService};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 12, 23).unwrap()
}

fn services() -> (
    TaskService<SqliteTaskRepository>,
    JournalService<SqliteJournalRepository>,
) {
    let database = Database::open_in_memory().expect("open database");
    (
        TaskService::new(SqliteTaskRepository::new(database.clone())),
        JournalService::new(SqliteJournalRepository::new(database)),
    )
}

#[test]
fn shared_tag_management_preserves_journal_only_tags_and_merges() {
    let (tasks, journal) = services();
    let inbox = tasks.default_list().expect("inbox");
    let task = tasks
        .create_task(
            TaskDraft {
                title: "Tagged task".to_owned(),
                tags: vec!["shared".to_owned(), "task-only".to_owned()],
                ..TaskDraft::new(inbox.id)
            },
            now(),
        )
        .expect("task");
    let journal_entry = journal
        .save_entry(
            JournalEntryDraft {
                entry_date: today(),
                title: "Tagged journal".to_owned(),
                body: "Body".to_owned(),
                tags: vec!["shared".to_owned(), "journal-only".to_owned()],
                links: Vec::new(),
            },
            now(),
        )
        .expect("journal entry");

    assert_eq!(
        tasks.tags().expect("task tags"),
        vec!["shared", "task-only"]
    );
    assert_eq!(
        tasks.all_tags().expect("all tags"),
        vec!["journal-only", "shared", "task-only"]
    );

    tasks.delete_task(task.id).expect("delete task");
    let entry = journal
        .entry_for_date(today())
        .expect("journal lookup")
        .expect("journal entry exists");
    assert_eq!(entry.tags, vec!["journal-only", "shared"]);
    assert_eq!(
        tasks.all_tags().expect("all tags after task delete"),
        vec!["journal-only", "shared"],
        "task cleanup must not delete journal-only or shared journal tags"
    );

    tasks
        .rename_tag("shared", "renamed")
        .expect("rename shared tag");
    let entry = journal
        .entry(journal_entry.id)
        .expect("journal lookup")
        .expect("journal entry exists");
    assert_eq!(entry.tags, vec!["journal-only", "renamed"]);

    tasks
        .rename_tag("journal-only", "renamed")
        .expect("merge journal-only into renamed");
    let entry = journal
        .entry(journal_entry.id)
        .expect("journal lookup")
        .expect("journal entry exists");
    assert_eq!(entry.tags, vec!["renamed"]);
    assert_eq!(tasks.all_tags().expect("all tags"), vec!["renamed"]);

    tasks.delete_tag("renamed").expect("delete shared tag");
    let entry = journal
        .entry(journal_entry.id)
        .expect("journal lookup")
        .expect("journal entry exists");
    assert!(entry.tags.is_empty());
    assert!(tasks.all_tags().expect("all tags").is_empty());
}
