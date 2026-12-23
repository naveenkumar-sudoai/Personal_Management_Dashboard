use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, NaiveDate, Utc};
use pcc_storage::{Database, SqliteTaskRepository, latest_version};
use pcc_tasks::{TaskDraft, TaskFilter, TaskId, TaskService};
use uuid::Uuid;

fn temp_directory(name: &str) -> PathBuf {
    let directory =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).expect("create target test directory");
    directory
}

fn timestamp() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-23T10:00:00Z")
        .expect("valid timestamp")
        .with_timezone(&Utc)
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 23).expect("valid date")
}

fn create_sample_task(database: Database) -> TaskId {
    let service = TaskService::new(SqliteTaskRepository::new(database));
    let inbox = service.default_list().expect("default list");
    let mut draft = TaskDraft::new(inbox.id);
    draft.title = "Backup me".to_owned();
    service
        .create_task(draft, timestamp())
        .expect("create task")
        .id
}

#[test]
fn opening_is_idempotent_and_keeps_structural_data() {
    let directory = temp_directory("database-reopen");
    let path = directory.join("pcc.sqlite3");

    let task_id = {
        let database = Database::open(&path).expect("open database");
        assert_eq!(database.path(), Some(path.as_path()));
        assert_eq!(
            database.schema_version().expect("schema version"),
            latest_version()
        );
        let service = TaskService::new(SqliteTaskRepository::new(database.clone()));
        assert_eq!(service.lists().expect("lists").len(), 1);
        create_sample_task(database)
    };

    let reopened = Database::open(&path).expect("reopen database");
    assert_eq!(
        reopened.schema_version().expect("schema version"),
        latest_version()
    );
    let service = TaskService::new(SqliteTaskRepository::new(reopened.clone()));
    assert_eq!(
        service.lists().expect("lists").len(),
        1,
        "the Inbox seed migration must not run twice"
    );
    assert!(service.task(task_id).expect("load task").is_some());
    let report = reopened.integrity_check().expect("integrity check");
    assert!(report.ok, "{report:?}");

    let _ = fs::remove_dir_all(directory);
}

#[test]
fn backup_produces_an_independent_readable_database() {
    let directory = temp_directory("database-backup");
    let path = directory.join("pcc.sqlite3");
    let backup_path = directory.join("backups").join("pcc-backup-test.sqlite3");
    let database = Database::open(&path).expect("open database");
    let task_id = create_sample_task(database.clone());

    database
        .backup_to(&backup_path)
        .expect("create database backup");
    assert!(backup_path.is_file());
    assert!(
        !backup_path
            .with_file_name("pcc-backup-test.sqlite3.partial")
            .exists(),
        "partial backup must be cleaned up"
    );

    let backup = Database::open(&backup_path).expect("open backup");
    let backup_service = TaskService::new(SqliteTaskRepository::new(backup));
    assert!(backup_service.task(task_id).expect("load task").is_some());
    assert_eq!(
        backup_service
            .task(task_id)
            .expect("load task")
            .unwrap()
            .title,
        "Backup me"
    );

    let overwrite_error = database
        .backup_to(&backup_path)
        .expect_err("existing backup must not be overwritten");
    assert!(
        overwrite_error
            .to_string()
            .contains("refusing to overwrite"),
        "{overwrite_error}"
    );
    assert!(
        !fs::read(&backup_path).expect("read backup").is_empty(),
        "the original backup must remain readable"
    );

    let _ = fs::remove_dir_all(directory);
}

#[test]
fn memory_database_can_be_backed_up() {
    let directory = temp_directory("database-memory-backup");
    let backup_path = directory.join("memory-backup.sqlite3");
    let database = Database::open_in_memory().expect("in-memory database");
    assert!(database.path().is_none());
    let task_id = create_sample_task(database.clone());

    database
        .backup_to(&backup_path)
        .expect("back up in-memory database");
    let backup = Database::open(&backup_path).expect("open backup");
    let service = TaskService::new(SqliteTaskRepository::new(backup));
    assert!(service.task(task_id).expect("load task").is_some());

    let _ = fs::remove_dir_all(directory);
}

#[test]
fn schema_counts_are_consistent_after_restore_like_reads() {
    let directory = temp_directory("database-counts");
    let path = directory.join("pcc.sqlite3");
    let database = Database::open(&path).expect("open database");
    let service = TaskService::new(SqliteTaskRepository::new(database));
    let inbox = service.default_list().expect("default list");
    assert_eq!(
        service.counts(today()).expect("counts"),
        pcc_tasks::TaskCounts::default()
    );

    let mut draft = TaskDraft::new(inbox.id);
    draft.title = "Due today".to_owned();
    draft.due_date = Some(today());
    service
        .create_task(draft, timestamp())
        .expect("create task");
    let counts = service.counts(today()).expect("counts after create");
    assert_eq!(counts.open, 1);
    assert_eq!(counts.due_today, 1);
    assert_eq!(counts.overdue, 0);

    let _ = fs::remove_dir_all(directory);
}

#[test]
fn restore_replaces_live_data_and_keeps_a_safety_backup() {
    let directory = temp_directory("database-restore");
    let path = directory.join("pcc.sqlite3");
    let backup_path = directory.join("backups").join("pcc-backup-restore.sqlite3");
    let safety_path = directory.join("backups").join("pcc-backup-safety.sqlite3");
    let database = Database::open(&path).expect("open database");
    let original_id = create_sample_task(database.clone());

    database
        .backup_to(&backup_path)
        .expect("create pre-change backup");

    let service = TaskService::new(SqliteTaskRepository::new(database.clone()));
    let inbox = service.default_list().expect("default list");
    let mut second = TaskDraft::new(inbox.id);
    second.title = "Created after the backup".to_owned();
    service
        .create_task(second, timestamp())
        .expect("create second task");
    assert_eq!(
        service
            .tasks(&TaskFilter::default(), today())
            .expect("tasks before restore")
            .len(),
        2
    );

    database
        .restore_from_backup(&backup_path, &safety_path)
        .expect("restore backup");

    let tasks = service
        .tasks(&TaskFilter::default(), today())
        .expect("tasks after restore");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, original_id);

    let mut after_restore = TaskDraft::new(inbox.id);
    after_restore.title = "Created after restore".to_owned();
    service
        .create_task(after_restore, timestamp())
        .expect("write after restore");
    assert_eq!(
        service
            .tasks(&TaskFilter::default(), today())
            .expect("tasks after restore write")
            .len(),
        2,
        "the restored live connection must remain writable"
    );

    let safety = Database::open(&safety_path).expect("open safety backup");
    let safety_service = TaskService::new(SqliteTaskRepository::new(safety));
    assert_eq!(
        safety_service
            .tasks(&TaskFilter::default(), today())
            .expect("safety tasks")
            .len(),
        2
    );
    assert!(database.integrity_check().expect("integrity").ok);
    let _ = fs::remove_dir_all(directory);
}

#[test]
fn restore_rejects_a_non_pcc_sqlite_file() {
    let directory = temp_directory("database-restore-invalid");
    let path = directory.join("pcc.sqlite3");
    let invalid = directory.join("not-a-backup.sqlite3");
    let safety = directory.join("safety.sqlite3");
    let database = Database::open(&path).expect("open database");
    let other = rusqlite::Connection::open(&invalid).expect("create unrelated sqlite file");
    other
        .execute_batch("CREATE TABLE unrelated (id INTEGER PRIMARY KEY);")
        .expect("create unrelated table");
    drop(other);

    let error = database
        .restore_from_backup(&invalid, &safety)
        .expect_err("must reject non-PCC file");
    assert!(
        error.to_string().contains("not a Personal Command Center"),
        "{error}"
    );
    assert!(
        !safety.exists(),
        "a rejected source must not create a safety copy"
    );
    let _ = fs::remove_dir_all(directory);
}
