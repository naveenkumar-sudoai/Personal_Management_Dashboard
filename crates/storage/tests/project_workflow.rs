//! End-to-end projects, milestones, timers and task links over SQLite.

use chrono::{NaiveDate, TimeZone, Utc};
use pcc_life::{ProjectDraft, ProjectFilter, ProjectMilestoneDraft, ProjectService, ProjectStatus};
use pcc_storage::{Database, SqliteProjectRepository, SqliteTaskRepository};
use pcc_tasks::{TaskDraft, TaskService};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn services() -> (
    ProjectService<SqliteProjectRepository>,
    TaskService<SqliteTaskRepository>,
) {
    let database = Database::open_in_memory().expect("open database");
    (
        ProjectService::new(SqliteProjectRepository::new(database.clone())),
        TaskService::new(SqliteTaskRepository::new(database)),
    )
}

#[test]
fn projects_milestones_and_tasks_round_trip() {
    let (projects, tasks) = services();
    let project = projects
        .create_project(
            ProjectDraft {
                name: "Personal Command Center".to_owned(),
                description: "Build the local-first desktop suite.".to_owned(),
                status: ProjectStatus::Active,
                start_date: Some(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()),
                target_date: Some(NaiveDate::from_ymd_opt(2027, 3, 31).unwrap()),
                repo_path: "/tmp/example".to_owned(),
                notes: "## Notes".to_owned(),
            },
            now(),
        )
        .expect("create project");
    assert_eq!(project.status, ProjectStatus::Active);
    assert_eq!(project.completed_milestones(), 0);

    let milestone = projects
        .add_milestone(
            project.id,
            ProjectMilestoneDraft {
                title: "Ship calendar".to_owned(),
                notes: String::new(),
                due_date: Some(NaiveDate::from_ymd_opt(2027, 1, 31).unwrap()),
            },
            now(),
        )
        .expect("milestone");
    projects
        .set_milestone_completed(milestone.id, true, now())
        .expect("complete milestone");
    let loaded = projects
        .project(project.id)
        .expect("load")
        .expect("project exists");
    assert_eq!(loaded.milestones.len(), 1);
    assert_eq!(loaded.completed_milestones(), 1);

    let inbox = tasks.default_list().expect("inbox");
    let task = tasks
        .create_task(
            TaskDraft {
                title: "Implement project view".to_owned(),
                list_id: inbox.id,
                ..TaskDraft::new(inbox.id)
            },
            now(),
        )
        .expect("task");
    projects
        .set_task_project(task.id, Some(project.id), now())
        .expect("link task");
    assert_eq!(
        projects.linked_tasks(project.id).expect("linked tasks"),
        vec![task.id]
    );
    assert_eq!(
        projects
            .projects_for_task(task.id)
            .expect("task projects")
            .len(),
        1
    );

    projects
        .set_status(project.id, ProjectStatus::Completed, now())
        .expect("complete project");
    let completed = projects
        .project(project.id)
        .expect("load")
        .expect("project exists");
    assert_eq!(completed.status, ProjectStatus::Completed);
    assert!(completed.completed_at.is_some());

    let filter = ProjectFilter {
        search: "command".to_owned(),
        status: Some(ProjectStatus::Completed),
    };
    assert_eq!(projects.projects(&filter).expect("filtered").len(), 1);

    projects
        .set_task_project(task.id, None, now())
        .expect("clear link");
    assert!(
        projects
            .linked_tasks(project.id)
            .expect("linked")
            .is_empty()
    );
    projects.delete_project(project.id).expect("delete project");
    assert!(projects.project(project.id).expect("lookup").is_none());
}

#[test]
fn timers_are_single_and_sessions_are_recorded() {
    let (projects, _tasks) = services();
    let project = projects
        .create_project(
            ProjectDraft {
                name: "Timer project".to_owned(),
                ..ProjectDraft::new()
            },
            now(),
        )
        .expect("create project");
    assert!(projects.active_session().expect("active").is_none());
    let session = projects
        .start_session(project.id, "Focused work", now())
        .expect("start timer");
    assert!(session.is_active());
    assert!(projects.start_session(project.id, "", now()).is_err());

    let stopped = projects
        .stop_session(session.id, now() + chrono::Duration::minutes(25))
        .expect("stop timer");
    assert_eq!(stopped.duration(), Some(chrono::Duration::minutes(25)));
    assert!(projects.active_session().expect("active").is_none());

    let session = projects
        .log_session(
            project.id,
            now() - chrono::Duration::hours(1),
            now(),
            "Manual session",
        )
        .expect("log session");
    assert!(!session.is_active());
    assert_eq!(projects.sessions(project.id).expect("sessions").len(), 2);
    projects.delete_session(session.id).expect("delete session");
    assert_eq!(projects.sessions(project.id).expect("sessions").len(), 1);

    projects
        .set_status(project.id, ProjectStatus::Completed, now())
        .expect("complete");
    assert!(projects.start_session(project.id, "", now()).is_err());
}

#[test]
fn pause_resume_segments_and_manual_correction_round_trip() {
    let (projects, _tasks) = services();
    let project = projects
        .create_project(
            ProjectDraft {
                name: "Paused project".to_owned(),
                ..ProjectDraft::new()
            },
            now(),
        )
        .expect("create project");
    let first = projects
        .start_session(project.id, "Focused", now())
        .expect("start");
    let paused = projects
        .pause_session(first.id, now() + chrono::Duration::minutes(10))
        .expect("pause");
    assert_eq!(paused.duration(), Some(chrono::Duration::minutes(10)));
    assert!(projects.active_session().expect("active").is_none());
    assert_eq!(
        projects
            .paused_timer()
            .expect("paused")
            .expect("paused timer")
            .project_id,
        project.id
    );
    assert!(
        projects
            .update_session(
                project.id,
                paused.id,
                now(),
                now() + chrono::Duration::minutes(5),
                "shortened",
            )
            .is_ok(),
        "a completed session can be corrected"
    );
    let resumed = projects
        .resume_paused_timer(now() + chrono::Duration::minutes(20))
        .expect("resume");
    assert_ne!(resumed.id, first.id);
    assert!(resumed.is_active());
    assert!(projects.paused_timer().expect("paused").is_none());
    let stopped = projects
        .stop_session(resumed.id, now() + chrono::Duration::minutes(35))
        .expect("stop");
    assert_eq!(stopped.duration(), Some(chrono::Duration::minutes(15)));

    let corrected = projects
        .update_session(
            project.id,
            stopped.id,
            now() + chrono::Duration::minutes(20),
            now() + chrono::Duration::minutes(40),
            "Corrected duration",
        )
        .expect("correct session");
    assert_eq!(corrected.duration(), Some(chrono::Duration::minutes(20)));
    assert_eq!(corrected.note, "Corrected duration");
    projects
        .delete_session(corrected.id)
        .expect("delete corrected session");

    let active = projects
        .start_session(project.id, "", now() + chrono::Duration::minutes(50))
        .expect("start another");
    assert!(
        projects
            .update_session(
                project.id,
                active.id,
                now() + chrono::Duration::minutes(50),
                now() + chrono::Duration::minutes(55),
                "active",
            )
            .is_err(),
        "the active timer must be stopped before correcting it"
    );
    projects
        .pause_session(active.id, now() + chrono::Duration::minutes(55))
        .expect("pause again");
    projects
        .start_session(
            project.id,
            "New timer",
            now() + chrono::Duration::minutes(60),
        )
        .expect("starting a timer discards the paused state");
    assert!(
        projects.paused_timer().expect("paused").is_none(),
        "starting a timer must clear the single paused state"
    );
}
