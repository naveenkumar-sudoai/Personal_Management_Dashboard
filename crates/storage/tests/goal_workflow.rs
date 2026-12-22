//! End-to-end goals, milestones, task links and progress over SQLite.

use chrono::{NaiveDate, TimeZone, Utc};
use pcc_life::{
    GoalDraft, GoalFilter, GoalHorizon, GoalService, GoalStatus, GoalStatusFilter, MilestoneDraft,
};
use pcc_storage::{Database, SqliteGoalRepository, SqliteTaskRepository};
use pcc_tasks::{TaskDraft, TaskService};

fn now() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 23, 9, 0, 0).unwrap()
}

fn services() -> (
    GoalService<SqliteGoalRepository>,
    TaskService<SqliteTaskRepository>,
) {
    let database = Database::open_in_memory().expect("open database");
    (
        GoalService::new(SqliteGoalRepository::new(database.clone())),
        TaskService::new(SqliteTaskRepository::new(database)),
    )
}

#[test]
fn goals_milestones_and_task_progress_round_trip() {
    let (goals, tasks) = services();
    let goal = goals
        .create_goal(
            GoalDraft {
                title: "Ship Personal Command Center".to_owned(),
                description: "Build the local-first desktop suite.".to_owned(),
                horizon: GoalHorizon::LongTerm,
                target_date: Some(NaiveDate::from_ymd_opt(2027, 3, 31).unwrap()),
            },
            now(),
        )
        .expect("create goal");
    assert_eq!(goal.status, GoalStatus::Active);
    assert!(goal.milestones.is_empty());

    let first = goals
        .add_milestone(
            goal.id,
            MilestoneDraft {
                title: "Planning modules".to_owned(),
                due_date: Some(NaiveDate::from_ymd_opt(2027, 1, 31).unwrap()),
            },
            now(),
        )
        .expect("first milestone");
    let second = goals
        .add_milestone(
            goal.id,
            MilestoneDraft {
                title: "Journal".to_owned(),
                due_date: None,
            },
            now(),
        )
        .expect("second milestone");
    assert_eq!(first.position, 0);
    assert_eq!(second.position, 1);

    let list = tasks.default_list().expect("inbox");
    let task = tasks
        .create_task(
            TaskDraft {
                title: "Implement goal editor".to_owned(),
                list_id: list.id,
                ..TaskDraft::new(list.id)
            },
            now(),
        )
        .expect("create task");
    goals
        .set_task_goal(task.id, Some(goal.id), now())
        .expect("link task");
    let linked = goals.goals_for_task(task.id).expect("task goals");
    assert_eq!(linked.len(), 1);
    assert_eq!(linked[0].id, goal.id);

    let progress = goals.progress(goal.id).expect("progress");
    assert_eq!(progress.milestone_total, 2);
    assert_eq!(progress.milestone_completed, 0);
    assert_eq!(progress.task_total, 1);
    assert_eq!(progress.task_completed, 0);
    assert_eq!(progress.percent(), 0);

    goals
        .set_milestone_completed(first.id, true, now())
        .expect("complete milestone");
    tasks
        .set_completed(
            task.id,
            true,
            now(),
            NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
        )
        .expect("complete task");
    let progress = goals.progress(goal.id).expect("progress");
    assert_eq!(progress.milestone_completed, 1);
    assert_eq!(progress.task_completed, 1);
    assert_eq!(progress.percent(), 67);

    let loaded = goals.goal(goal.id).expect("load").expect("goal exists");
    assert_eq!(loaded.milestones.len(), 2);
    assert!(loaded.milestones[0].completed_at.is_some());

    goals
        .set_task_goal(task.id, None, now())
        .expect("clear goal link");
    assert!(goals.goals_for_task(task.id).expect("links").is_empty());
    assert_eq!(goals.progress(goal.id).expect("progress").task_total, 0);

    goals
        .set_status(goal.id, GoalStatus::Completed, now())
        .expect("complete goal");
    let completed = goals.goal(goal.id).expect("goal").expect("exists");
    assert!(completed.completed_at.is_some());
    assert_eq!(
        goals
            .goals(&GoalFilter::default())
            .expect("active goals")
            .len(),
        0
    );
    assert_eq!(
        goals
            .goals(&GoalFilter {
                status: GoalStatusFilter::Completed,
                ..GoalFilter::default()
            })
            .expect("completed goals")
            .len(),
        1
    );
    goals
        .set_status(goal.id, GoalStatus::Active, now())
        .expect("reopen goal");
    assert!(
        goals
            .goal(goal.id)
            .expect("goal")
            .expect("exists")
            .completed_at
            .is_none()
    );
}

#[test]
fn goal_filters_validation_and_cascades_are_safe() {
    let (goals, tasks) = services();
    let long = goals
        .create_goal(
            GoalDraft {
                title: "Long horizon".to_owned(),
                description: "Personal".to_owned(),
                horizon: GoalHorizon::LongTerm,
                target_date: None,
            },
            now(),
        )
        .expect("long goal");
    goals
        .create_goal(
            GoalDraft {
                title: "Short horizon".to_owned(),
                description: "Work".to_owned(),
                horizon: GoalHorizon::ShortTerm,
                target_date: None,
            },
            now(),
        )
        .expect("short goal");
    assert_eq!(
        goals
            .goals(&GoalFilter {
                horizon: Some(GoalHorizon::LongTerm),
                ..GoalFilter::default()
            })
            .expect("horizon filter")
            .len(),
        1
    );
    assert_eq!(
        goals
            .goals(&GoalFilter {
                search: "long".to_owned(),
                ..GoalFilter::default()
            })
            .expect("text filter")
            .len(),
        1
    );

    assert!(
        goals
            .create_goal(
                GoalDraft {
                    title: "   ".to_owned(),
                    description: String::new(),
                    horizon: GoalHorizon::ShortTerm,
                    target_date: None,
                },
                now(),
            )
            .is_err()
    );
    assert!(
        goals
            .add_milestone(
                long.id,
                MilestoneDraft {
                    title: "  ".to_owned(),
                    due_date: None,
                },
                now(),
            )
            .is_err()
    );

    let list = tasks.default_list().expect("inbox");
    let task = tasks
        .create_task(
            TaskDraft {
                title: "Linked task".to_owned(),
                list_id: list.id,
                ..TaskDraft::new(list.id)
            },
            now(),
        )
        .expect("create task");
    goals
        .set_task_goal(task.id, Some(long.id), now())
        .expect("link");
    let milestone = goals
        .add_milestone(
            long.id,
            MilestoneDraft {
                title: "Milestone".to_owned(),
                due_date: None,
            },
            now(),
        )
        .expect("milestone");

    // Deleting a goal removes its milestones and task links but not the task.
    goals.delete_goal(long.id).expect("delete goal");
    assert!(goals.goal(long.id).expect("goal").is_none());
    assert!(
        goals
            .milestone(milestone.id)
            .expect("milestone lookup")
            .is_none()
    );
    assert!(tasks.task(task.id).expect("task").is_some());
    assert!(goals.goals_for_task(task.id).expect("links").is_empty());
}
