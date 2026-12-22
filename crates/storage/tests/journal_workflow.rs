//! Journal CRUD, tags, links, search and Markdown rendering over SQLite.

use chrono::{NaiveDate, TimeZone, Utc};
use pcc_life::{
    GoalId, JournalEntryDraft, JournalFilter, JournalLinkTarget, JournalService, render_markdown,
};
use pcc_storage::{Database, SqliteJournalRepository};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 21, 0, 0).unwrap()
}

fn journal() -> JournalService<SqliteJournalRepository> {
    let database = Database::open_in_memory().expect("open database");
    JournalService::new(SqliteJournalRepository::new(database))
}

#[test]
fn journal_entries_replace_tags_links_and_search() {
    let journal = journal();
    let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    let goal_id = GoalId::new();
    let entry = journal
        .save_entry(
            JournalEntryDraft {
                entry_date: date,
                title: "Good day".to_owned(),
                body: "Built the journal.".to_owned(),
                tags: vec!["Work".to_owned(), "personal".to_owned()],
                links: vec![JournalLinkTarget::Goal(goal_id)],
            },
            now(),
        )
        .expect("save journal");
    assert_eq!(entry.title, "Good day");
    assert_eq!(entry.tags.len(), 2);
    assert_eq!(entry.links.len(), 1);

    let updated = journal
        .save_entry(
            JournalEntryDraft {
                entry_date: date,
                title: "A better day".to_owned(),
                body: "Refined the journal.".to_owned(),
                tags: vec!["work".to_owned()],
                links: vec![],
            },
            now(),
        )
        .expect("update journal");
    assert_eq!(updated.id, entry.id);
    assert_eq!(updated.title, "A better day");
    assert_eq!(updated.tags, vec!["Work".to_owned()]);
    assert!(updated.links.is_empty());
    let loaded = journal
        .entry_for_date(date)
        .expect("load")
        .expect("entry exists");
    assert_eq!(loaded.id, entry.id);
    assert_eq!(loaded.body, "Refined the journal.");

    let found = journal
        .entries(&JournalFilter {
            search: "refined".to_owned(),
            ..JournalFilter::default()
        })
        .expect("search");
    assert_eq!(found.len(), 1);
    let none = journal
        .entries(&JournalFilter {
            search: "nothing".to_owned(),
            ..JournalFilter::default()
        })
        .expect("search");
    assert!(none.is_empty());

    let markdown = render_markdown(&loaded);
    assert!(markdown.contains("# A better day"));
    assert!(markdown.contains("Refined the journal."));
    assert!(markdown.contains("#Work"));

    journal.delete_entry(entry.id).expect("delete");
    assert!(journal.entry_for_date(date).expect("lookup").is_none());
    assert!(
        journal
            .entries(&JournalFilter::default())
            .expect("entries")
            .is_empty()
    );
}

#[test]
fn journal_validation_and_daily_uniqueness() {
    let journal = journal();
    let date = NaiveDate::from_ymd_opt(2026, 12, 23).unwrap();
    let empty = journal
        .save_entry(JournalEntryDraft::new(date), now())
        .expect("empty daily entry is allowed for autosave");
    assert_eq!(empty.entry_date, date);
    let too_long = journal.save_entry(
        JournalEntryDraft {
            entry_date: NaiveDate::from_ymd_opt(2026, 12, 24).unwrap(),
            title: "x".repeat(201),
            body: String::new(),
            tags: vec![],
            links: vec![],
        },
        now(),
    );
    assert!(too_long.is_err());
}
