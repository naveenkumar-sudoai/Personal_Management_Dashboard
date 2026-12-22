use chrono::{DateTime, Days, NaiveDate, Utc};
use pcc_storage::{Database, SqliteTaskRepository};
use pcc_tasks::{
    DueFilter, SubtaskDraft, Task, TaskDraft, TaskFilter, TaskId, TaskListId, TaskPriority,
    TaskRecurrence, TaskRepository, TaskService, TaskStatusFilter,
};
use uuid::Uuid;

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-23T10:00:00Z")
        .expect("valid timestamp")
        .with_timezone(&Utc)
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 23).expect("valid date")
}

fn day(offset: i64) -> NaiveDate {
    if offset >= 0 {
        today()
            .checked_add_days(Days::new(offset as u64))
            .expect("valid date")
    } else {
        today()
            .checked_sub_days(Days::new((-offset) as u64))
            .expect("valid date")
    }
}

fn service() -> (TaskService<SqliteTaskRepository>, pcc_tasks::TaskList) {
    let database = Database::open_in_memory().expect("in-memory database");
    let repository = SqliteTaskRepository::new(database);
    let service = TaskService::new(repository);
    let inbox = service.default_list().expect("default list");
    (service, inbox)
}

fn draft(list_id: TaskListId, title: &str) -> TaskDraft {
    TaskDraft {
        title: title.to_owned(),
        list_id,
        ..TaskDraft::new(list_id)
    }
}

#[test]
fn task_crud_round_trips_tags_subtasks_and_history() {
    let (service, inbox) = service();
    let mut new_task = draft(inbox.id, "  Write the project report  ");
    new_task.notes = "Include the open risks.".to_owned();
    new_task.priority = TaskPriority::High;
    new_task.due_date = Some(day(1));
    new_task.tags = vec!["#Work".to_owned(), "work".to_owned(), "home".to_owned()];
    new_task.subtasks = vec![
        SubtaskDraft {
            id: None,
            title: "  Draft outline ".to_owned(),
            completed: false,
        },
        SubtaskDraft {
            id: None,
            title: "Ask for review".to_owned(),
            completed: true,
        },
    ];

    let created = service.create_task(new_task, now()).expect("create task");
    assert_eq!(created.title, "Write the project report");
    assert_eq!(created.tags, vec!["home", "Work"]);
    assert_eq!(created.subtasks.len(), 2);
    assert_eq!(created.subtasks[0].title, "Draft outline");
    assert_eq!(created.subtasks[1].position, 1);
    assert_eq!(created.created_at, now());
    assert!(!created.is_completed());

    let fetched = service
        .task(created.id)
        .expect("load task")
        .expect("task exists");
    assert_eq!(fetched, created);

    let mut update = TaskDraft::from_task(&fetched);
    update.title = "Write the final project report".to_owned();
    update.tags = vec!["home".to_owned()];
    update.subtasks.remove(1);
    let updated = service
        .update_task(created.id, update, now())
        .expect("update task");
    assert_eq!(updated.title, "Write the final project report");
    assert_eq!(updated.tags, vec!["home"]);
    assert_eq!(updated.subtasks.len(), 1);
    assert_eq!(updated.created_at, fetched.created_at);
    assert_eq!(updated.completed_at, fetched.completed_at);
    assert_eq!(updated.id, fetched.id);

    assert_eq!(service.tags().expect("tags"), vec!["home"]);
    assert_eq!(service.repository().tags().expect("tags"), vec!["home"]);

    let completed = service
        .set_completed(created.id, true, now(), today())
        .expect("complete task");
    assert!(completed.task.completed_at.is_some());
    assert!(completed.next_task.is_none());

    let completed_tasks = service
        .tasks(
            &TaskFilter {
                status: TaskStatusFilter::Completed,
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("completed tasks");
    assert_eq!(completed_tasks.len(), 1);
    assert_eq!(completed_tasks[0].id, created.id);

    service.delete_task(created.id).expect("delete task");
    assert!(
        service
            .task(created.id)
            .expect("load deleted task")
            .is_none()
    );
    assert!(service.tags().expect("tags after delete").is_empty());
}

#[test]
fn invalid_inputs_return_actionable_errors() {
    let (service, inbox) = service();

    let mut empty = draft(inbox.id, "   ");
    empty.due_date = Some(today());
    let error = service.create_task(empty, now()).expect_err("empty title");
    assert!(error.is_validation(), "unexpected error: {error}");

    let mut repeating_without_date = draft(inbox.id, "Repeat forever");
    repeating_without_date.recurrence = TaskRecurrence::Daily;
    let error = service
        .create_task(repeating_without_date, now())
        .expect_err("recurrence without date");
    assert!(error.is_validation(), "unexpected error: {error}");

    let mut missing_list = draft(inbox.id, "Nowhere");
    missing_list.list_id = TaskListId::new();
    let error = service
        .create_task(missing_list, now())
        .expect_err("missing list");
    assert!(error.is_validation(), "unexpected error: {error}");

    let mut empty_subtask = draft(inbox.id, "Task");
    empty_subtask.subtasks.push(SubtaskDraft {
        id: None,
        title: "   ".to_owned(),
        completed: false,
    });
    let error = service
        .create_task(empty_subtask, now())
        .expect_err("empty subtask");
    assert!(error.is_validation(), "unexpected error: {error}");
}

#[test]
fn list_and_category_management_preserves_task_integrity() {
    let (service, inbox) = service();
    let work = service
        .create_list("Work", "#60a5fa", now())
        .expect("create list");
    assert_eq!(work.color, "#60A5FA");
    let error = service
        .create_list("work", "#60A5FA", now())
        .expect_err("duplicate list name");
    assert!(error.to_string().contains("already exists"), "{error}");

    let renamed = service
        .update_list(work.id, "Deep work", "#A78BFA", now())
        .expect("update list");
    assert_eq!(renamed.name, "Deep work");
    assert!(!renamed.is_default);

    let default_error = service
        .delete_list(inbox.id)
        .expect_err("default list is protected");
    assert!(
        default_error.to_string().contains("Inbox"),
        "{default_error}"
    );

    let task = service
        .create_task(draft(work.id, "Ship firmware"), now())
        .expect("create task in list");
    let non_empty = service
        .delete_list(work.id)
        .expect_err("non-empty list is protected");
    assert!(
        non_empty.to_string().contains("still contains tasks"),
        "{non_empty}"
    );

    let mut moved = TaskDraft::from_task(&task);
    moved.list_id = inbox.id;
    let moved_task = service
        .update_task(task.id, moved, now())
        .expect("move task to Inbox");
    service.delete_list(work.id).expect("delete empty list");

    let category = service
        .create_category("Administration", now())
        .expect("create category");
    let category_error = service
        .create_category("administration", now())
        .expect_err("duplicate category name");
    assert!(
        category_error.to_string().contains("already exists"),
        "{category_error}"
    );

    let renamed_category = service
        .update_category(category.id, "Admin", now())
        .expect("rename category");
    assert_eq!(renamed_category.name, "Admin");

    let mut categorised = TaskDraft::from_task(&moved_task);
    categorised.category_id = Some(category.id);
    let task = service
        .update_task(moved_task.id, categorised, now())
        .expect("categorise task");
    assert_eq!(task.category_id, Some(category.id));

    service
        .delete_category(category.id)
        .expect("delete category");
    let task = service
        .task(task.id)
        .expect("load task")
        .expect("task exists");
    assert!(
        task.category_id.is_none(),
        "category deletion must null the reference"
    );
    let missing = service
        .delete_category(category.id)
        .expect_err("deleting a missing category is rejected");
    assert!(
        matches!(missing, pcc_core::PccError::NotFound(_)),
        "{missing}"
    );
}

#[test]
fn filters_cover_daily_weekly_search_and_counts() {
    let (service, inbox) = service();
    let category = service
        .create_category("Focus", now())
        .expect("create category");

    let mut today_task = draft(inbox.id, "Alpha today");
    today_task.due_date = Some(day(0));
    today_task.priority = TaskPriority::High;
    today_task.category_id = Some(category.id);
    today_task.tags = vec!["focus".to_owned()];
    let today_task = service.create_task(today_task, now()).expect("today task");

    let mut overdue = draft(inbox.id, "Overdue");
    overdue.due_date = Some(day(-3));
    service.create_task(overdue, now()).expect("overdue task");

    let mut this_week = draft(inbox.id, "This week");
    this_week.due_date = Some(day(2));
    this_week.priority = TaskPriority::Low;
    service
        .create_task(this_week, now())
        .expect("this week task");

    let mut next_week = draft(inbox.id, "Next week");
    next_week.due_date = Some(day(7));
    next_week.priority = TaskPriority::Low;
    service
        .create_task(next_week, now())
        .expect("next week task");

    service
        .create_task(draft(inbox.id, "No date"), now())
        .expect("undated task");

    let completed_source = service
        .create_task(draft(inbox.id, "Done today"), now())
        .expect("task to complete");
    service
        .set_completed(completed_source.id, true, now(), today())
        .expect("complete task");

    let open = service
        .tasks(&TaskFilter::default(), today())
        .expect("open tasks");
    assert_eq!(open.len(), 5);

    let due_today = service
        .tasks(
            &TaskFilter {
                due: DueFilter::Today,
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("today filter");
    assert_eq!(due_today.len(), 1);
    assert_eq!(due_today[0].id, today_task.id);

    let this_week_tasks = service
        .tasks(
            &TaskFilter {
                due: DueFilter::ThisWeek,
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("week filter");
    assert_eq!(this_week_tasks.len(), 2);

    let upcoming = service
        .tasks(
            &TaskFilter {
                due: DueFilter::Upcoming,
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("upcoming filter");
    assert_eq!(upcoming.len(), 2);

    let overdue_tasks = service
        .tasks(
            &TaskFilter {
                due: DueFilter::Overdue,
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("overdue filter");
    assert_eq!(overdue_tasks.len(), 1);
    assert_eq!(overdue_tasks[0].title, "Overdue");

    let undated = service
        .tasks(
            &TaskFilter {
                due: DueFilter::NoDue,
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("undated filter");
    assert_eq!(undated.len(), 1);

    let searched = service
        .tasks(
            &TaskFilter {
                search: Some("ALPHA".to_owned()),
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("search");
    assert_eq!(searched.len(), 1);
    assert_eq!(searched[0].id, today_task.id);

    let by_tag = service
        .tasks(
            &TaskFilter {
                tag: Some("#fOcUs".to_owned()),
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("tag filter");
    assert_eq!(by_tag.len(), 1);

    let by_category = service
        .tasks(
            &TaskFilter {
                category_id: Some(category.id),
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("category filter");
    assert_eq!(by_category.len(), 1);

    let low = service
        .tasks(
            &TaskFilter {
                priority: Some(TaskPriority::Low),
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("priority filter");
    assert_eq!(low.len(), 2);

    let limited = service
        .tasks(
            &TaskFilter {
                limit: Some(2),
                ..TaskFilter::default()
            },
            today(),
        )
        .expect("limited query");
    assert_eq!(limited.len(), 2);

    let counts = service.counts(today()).expect("counts");
    assert_eq!(counts.open, 5);
    assert_eq!(counts.due_today, 1);
    assert_eq!(counts.overdue, 1);
    assert_eq!(counts.due_this_week, 2);
    assert_eq!(counts.completed, 1);
}

#[test]
fn recurring_tasks_generate_one_successor_and_survive_reopen() {
    let (service, inbox) = service();
    let mut recurring = draft(inbox.id, "Daily review");
    recurring.due_date = Some(today());
    recurring.recurrence = TaskRecurrence::Daily;
    recurring.tags = vec!["routine".to_owned()];
    recurring.subtasks.push(SubtaskDraft {
        id: None,
        title: "Read notes".to_owned(),
        completed: true,
    });
    let task = service
        .create_task(recurring, now())
        .expect("create recurring task");

    let completed = service
        .set_completed(task.id, true, now(), today())
        .expect("complete recurring task");
    let successor = completed.next_task.expect("next occurrence");
    assert_eq!(successor.due_date, Some(day(1)));
    assert_eq!(successor.recurrence, TaskRecurrence::Daily);
    assert_eq!(successor.recurrence_source_id, Some(task.id));
    assert_eq!(successor.tags, vec!["routine"]);
    assert_eq!(successor.subtasks.len(), 1);
    assert!(!successor.subtasks[0].completed);
    assert_ne!(successor.subtasks[0].id, task.subtasks[0].id);

    let open = service
        .tasks(&TaskFilter::default(), today())
        .expect("open tasks");
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].id, successor.id);

    // Completing the already-complete task again must not create a second copy.
    let again = service
        .set_completed(task.id, true, now(), today())
        .expect("idempotent complete");
    assert_eq!(
        again.next_task.expect("existing successor").id,
        successor.id
    );
    assert_eq!(
        service
            .tasks(&TaskFilter::default(), today())
            .expect("open tasks")
            .len(),
        1
    );

    // Reopening preserves the already-scheduled next instance, and re-completing
    // still does not duplicate it.
    service
        .set_completed(task.id, false, now(), today())
        .expect("reopen");
    assert_eq!(
        service
            .tasks(&TaskFilter::default(), today())
            .expect("open tasks")
            .len(),
        2
    );
    let recompleted = service
        .set_completed(task.id, true, now(), today())
        .expect("complete again");
    assert_eq!(
        recompleted.next_task.expect("existing successor").id,
        successor.id
    );
    assert_eq!(
        service
            .tasks(&TaskFilter::default(), today())
            .expect("open tasks")
            .len(),
        1
    );
}

#[test]
fn computed_due_dates_skip_the_reference_day() {
    let (service, inbox) = service();
    let mut weekly = draft(inbox.id, "Weekly reset");
    weekly.due_date = Some(day(-7));
    weekly.recurrence = TaskRecurrence::Weekly;
    let task = service
        .create_task(weekly, now())
        .expect("create weekly task");

    let completed = service
        .set_completed(task.id, true, now(), today())
        .expect("complete weekly task");
    assert_eq!(
        completed.next_task.expect("next weekly").due_date,
        Some(day(7)),
        "an overdue weekly task completed today should not be due again today"
    );
}

#[test]
fn repository_rejects_foreign_key_violations() {
    let (service, inbox) = service();
    let task = service
        .create_task(draft(inbox.id, "Known task"), now())
        .expect("create task");
    let mut orphan = Task {
        id: TaskId::new(),
        title: "Orphan".to_owned(),
        notes: String::new(),
        list_id: TaskListId::new(),
        category_id: None,
        priority: TaskPriority::Medium,
        due_date: None,
        recurrence: TaskRecurrence::None,
        recurrence_source_id: None,
        completed_at: None,
        created_at: now(),
        updated_at: now(),
        tags: Vec::new(),
        subtasks: Vec::new(),
    };
    let error = service
        .repository()
        .save_task(&orphan)
        .expect_err("foreign key must be enforced");
    assert!(error.to_string().contains("no longer exists"), "{error}");
    orphan.id = task.id;
    orphan.list_id = inbox.id;
    service
        .repository()
        .save_task(&orphan)
        .expect("valid task save");
}

#[test]
fn ids_remain_stable_and_unique() {
    let (service, inbox) = service();
    let first = service
        .create_task(draft(inbox.id, "One"), now())
        .expect("first task");
    let second = service
        .create_task(draft(inbox.id, "Two"), now())
        .expect("second task");
    assert_ne!(first.id, second.id);
    let parsed: TaskId = first.id.to_string().parse().expect("parse id");
    assert_eq!(parsed, first.id);
    assert!(Uuid::parse_str(&first.id.to_string()).is_ok());
}
