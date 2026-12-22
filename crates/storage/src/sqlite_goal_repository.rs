//! SQLite implementation of the goal repository boundary.

use std::str::FromStr;

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_life::{
    Goal, GoalFilter, GoalHorizon, GoalId, GoalProgress, GoalRepository, GoalStatus,
    GoalStatusFilter, Milestone, MilestoneId,
};
use pcc_tasks::TaskId;
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const GOAL_SELECT: &str = "SELECT id, title, description, horizon, status, target_date, \
                           completed_at, created_at, updated_at FROM goals";

/// SQLite goal, milestone and goal-task link repository.
#[derive(Clone, Debug)]
pub struct SqliteGoalRepository {
    database: Database,
}

impl SqliteGoalRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    fn load_milestones(connection: &Connection, goal_id: GoalId) -> Result<Vec<Milestone>> {
        let mut statement = connection
            .prepare(
                "SELECT id, goal_id, title, due_date, completed_at, position, created_at, updated_at \
                 FROM goal_milestones WHERE goal_id = ?1 ORDER BY position, created_at",
            )
            .map_err(|error| PccError::Database(format!("Prepare goal milestones: {error}")))?;
        let rows = statement
            .query_map([goal_id.to_string()], milestone_record)
            .map_err(|error| PccError::Database(format!("Query goal milestones: {error}")))?;
        let mut milestones = Vec::new();
        for row in rows {
            milestones.push(hydrate_milestone(row.map_err(|error| {
                PccError::Database(format!("Read goal milestone row: {error}"))
            })?)?);
        }
        Ok(milestones)
    }

    fn get_goal(connection: &Connection, id: GoalId) -> Result<Option<Goal>> {
        let record = connection
            .query_row(
                &format!("{GOAL_SELECT} WHERE id = ?1"),
                [id.to_string()],
                goal_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read goal: {error}")))?;
        let Some(record) = record else {
            return Ok(None);
        };
        let mut goal = hydrate_goal(record)?;
        goal.milestones = Self::load_milestones(connection, goal.id)?;
        Ok(Some(goal))
    }
}

impl GoalRepository for SqliteGoalRepository {
    fn goals(&self, filter: &GoalFilter) -> Result<Vec<Goal>> {
        let connection = self.database.lock()?;
        let status = match filter.status {
            GoalStatusFilter::Active => Some(GoalStatus::Active.as_str()),
            GoalStatusFilter::Completed => Some(GoalStatus::Completed.as_str()),
            GoalStatusFilter::Archived => Some(GoalStatus::Archived.as_str()),
            GoalStatusFilter::All => None,
        };
        let horizon = filter.horizon.map(GoalHorizon::as_str);
        let search = filter.search.trim();
        let sql = format!(
            "{GOAL_SELECT}
             WHERE (?1 IS NULL OR status = ?1)
               AND (?2 IS NULL OR horizon = ?2)
               AND (?3 = '' OR instr(lower(title), lower(?3)) > 0
                    OR instr(lower(description), lower(?3)) > 0)
             ORDER BY CASE status WHEN 'active' THEN 0 WHEN 'completed' THEN 1 ELSE 2 END,
                      CASE WHEN target_date IS NULL THEN 1 ELSE 0 END,
                      target_date ASC, created_at DESC"
        );
        let mut statement = connection
            .prepare(&sql)
            .map_err(|error| PccError::Database(format!("Prepare goal list: {error}")))?;
        let rows = statement
            .query_map(params![status, horizon, search], goal_record)
            .map_err(|error| PccError::Database(format!("Query goals: {error}")))?;
        let mut goals = Vec::new();
        for row in rows {
            let mut goal = hydrate_goal(
                row.map_err(|error| PccError::Database(format!("Read goal row: {error}")))?,
            )?;
            goal.milestones = SqliteGoalRepository::load_milestones(&connection, goal.id)?;
            goals.push(goal);
        }
        Ok(goals)
    }

    fn goal(&self, id: GoalId) -> Result<Option<Goal>> {
        let connection = self.database.lock()?;
        SqliteGoalRepository::get_goal(&connection, id)
    }

    fn save_goal(&self, goal: &Goal) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO goals
                    (id, title, description, horizon, status, target_date, completed_at,
                     created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    description = excluded.description,
                    horizon = excluded.horizon,
                    status = excluded.status,
                    target_date = excluded.target_date,
                    completed_at = excluded.completed_at,
                    updated_at = excluded.updated_at",
                params![
                    goal.id.to_string(),
                    goal.title,
                    goal.description,
                    goal.horizon.as_str(),
                    goal.status.as_str(),
                    goal.target_date.map(|date| date.to_string()),
                    goal.completed_at.as_ref().map(format_timestamp),
                    format_timestamp(&goal.created_at),
                    format_timestamp(&goal.updated_at),
                ],
            )
            .map_err(|error| goal_error("save goal", error))?;
        Ok(())
    }

    fn delete_goal(&self, id: GoalId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM goals WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete goal: {error}")))?;
        Ok(())
    }

    fn milestones(&self, goal_id: GoalId) -> Result<Vec<Milestone>> {
        let connection = self.database.lock()?;
        SqliteGoalRepository::load_milestones(&connection, goal_id)
    }

    fn milestone(&self, id: MilestoneId) -> Result<Option<Milestone>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                "SELECT id, goal_id, title, due_date, completed_at, position, created_at, updated_at \
                 FROM goal_milestones WHERE id = ?1",
                [id.to_string()],
                milestone_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read milestone: {error}")))?;
        record.map(hydrate_milestone).transpose()
    }

    fn save_milestone(&self, milestone: &Milestone) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO goal_milestones
                    (id, goal_id, title, due_date, completed_at, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    title = excluded.title,
                    due_date = excluded.due_date,
                    completed_at = excluded.completed_at,
                    position = excluded.position,
                    updated_at = excluded.updated_at",
                params![
                    milestone.id.to_string(),
                    milestone.goal_id.to_string(),
                    milestone.title,
                    milestone.due_date.map(|date| date.to_string()),
                    milestone.completed_at.as_ref().map(format_timestamp),
                    milestone.position,
                    format_timestamp(&milestone.created_at),
                    format_timestamp(&milestone.updated_at),
                ],
            )
            .map_err(|error| goal_error("save milestone", error))?;
        Ok(())
    }

    fn delete_milestone(&self, id: MilestoneId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM goal_milestones WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete milestone: {error}")))?;
        Ok(())
    }

    fn link_task(&self, goal_id: GoalId, task_id: TaskId, now: DateTime<Utc>) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO goal_tasks (goal_id, task_id, created_at)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(goal_id, task_id) DO NOTHING",
                params![
                    goal_id.to_string(),
                    task_id.to_string(),
                    format_timestamp(&now)
                ],
            )
            .map_err(|error| goal_error("link task to goal", error))?;
        Ok(())
    }

    fn unlink_task(&self, goal_id: GoalId, task_id: TaskId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM goal_tasks WHERE goal_id = ?1 AND task_id = ?2",
                params![goal_id.to_string(), task_id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Unlink task from goal: {error}")))?;
        Ok(())
    }

    fn set_task_goal(
        &self,
        task_id: TaskId,
        goal_id: Option<GoalId>,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let connection = self.database.lock()?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| PccError::Database(format!("Start task goal update: {error}")))?;
        transaction
            .execute(
                "DELETE FROM goal_tasks WHERE task_id = ?1",
                [task_id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Clear task goals: {error}")))?;
        if let Some(goal_id) = goal_id {
            transaction
                .execute(
                    "INSERT INTO goal_tasks (goal_id, task_id, created_at) VALUES (?1, ?2, ?3)",
                    params![
                        goal_id.to_string(),
                        task_id.to_string(),
                        format_timestamp(&now)
                    ],
                )
                .map_err(|error| goal_error("assign task to goal", error))?;
        }
        transaction
            .commit()
            .map_err(|error| PccError::Database(format!("Commit task goal update: {error}")))?;
        Ok(())
    }

    fn goals_for_task(&self, task_id: TaskId) -> Result<Vec<Goal>> {
        let connection = self.database.lock()?;
        let sql = format!(
            "{GOAL_SELECT}
             WHERE id IN (SELECT goal_id FROM goal_tasks WHERE task_id = ?1)
             ORDER BY CASE status WHEN 'active' THEN 0 WHEN 'completed' THEN 1 ELSE 2 END,
                      created_at DESC"
        );
        let mut statement = connection
            .prepare(&sql)
            .map_err(|error| PccError::Database(format!("Prepare task goal list: {error}")))?;
        let rows = statement
            .query_map([task_id.to_string()], goal_record)
            .map_err(|error| PccError::Database(format!("Query task goals: {error}")))?;
        let mut goals = Vec::new();
        for row in rows {
            let mut goal =
                hydrate_goal(row.map_err(|error| {
                    PccError::Database(format!("Read task goal row: {error}"))
                })?)?;
            goal.milestones = SqliteGoalRepository::load_milestones(&connection, goal.id)?;
            goals.push(goal);
        }
        Ok(goals)
    }

    fn linked_tasks(&self, goal_id: GoalId) -> Result<Vec<TaskId>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(
                "SELECT task_id FROM goal_tasks WHERE goal_id = ?1 ORDER BY created_at, task_id",
            )
            .map_err(|error| PccError::Database(format!("Prepare linked tasks: {error}")))?;
        let rows = statement
            .query_map([goal_id.to_string()], |row| row.get::<_, String>(0))
            .map_err(|error| PccError::Database(format!("Query linked tasks: {error}")))?;
        let mut tasks = Vec::new();
        for row in rows {
            let value = row.map_err(|error| {
                PccError::Database(format!("Read linked task identifier: {error}"))
            })?;
            tasks.push(parse_id::<TaskId>(&value, "linked task")?);
        }
        Ok(tasks)
    }

    fn progress(&self, goal_id: GoalId) -> Result<GoalProgress> {
        let connection = self.database.lock()?;
        let (milestone_total, milestone_completed): (u32, u32) = connection
            .query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(CASE WHEN completed_at IS NOT NULL THEN 1 ELSE 0 END), 0)
                 FROM goal_milestones WHERE goal_id = ?1",
                [goal_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| PccError::Database(format!("Goal milestone progress: {error}")))?;
        let (task_total, task_completed): (u32, u32) = connection
            .query_row(
                "SELECT COUNT(*),
                        COALESCE(SUM(CASE WHEN t.completed_at IS NOT NULL THEN 1 ELSE 0 END), 0)
                 FROM goal_tasks gt JOIN tasks t ON t.id = gt.task_id
                 WHERE gt.goal_id = ?1",
                [goal_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| PccError::Database(format!("Goal task progress: {error}")))?;
        Ok(GoalProgress {
            milestone_total,
            milestone_completed,
            task_total,
            task_completed,
        })
    }
}

#[derive(Debug)]
struct GoalRecord {
    id: String,
    title: String,
    description: String,
    horizon: String,
    status: String,
    target_date: Option<String>,
    completed_at: Option<String>,
    created_at: String,
    updated_at: String,
}

#[derive(Debug)]
struct MilestoneRecord {
    id: String,
    goal_id: String,
    title: String,
    due_date: Option<String>,
    completed_at: Option<String>,
    position: i64,
    created_at: String,
    updated_at: String,
}

fn goal_record(row: &Row<'_>) -> rusqlite::Result<GoalRecord> {
    Ok(GoalRecord {
        id: row.get("id")?,
        title: row.get("title")?,
        description: row.get("description")?,
        horizon: row.get("horizon")?,
        status: row.get("status")?,
        target_date: row.get("target_date")?,
        completed_at: row.get("completed_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn milestone_record(row: &Row<'_>) -> rusqlite::Result<MilestoneRecord> {
    Ok(MilestoneRecord {
        id: row.get("id")?,
        goal_id: row.get("goal_id")?,
        title: row.get("title")?,
        due_date: row.get("due_date")?,
        completed_at: row.get("completed_at")?,
        position: row.get("position")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_goal(record: GoalRecord) -> Result<Goal> {
    let id = parse_id::<GoalId>(&record.id, "goal")?;
    let horizon = GoalHorizon::from_storage(&record.horizon).ok_or_else(|| {
        PccError::Database(format!(
            "Invalid goal horizon stored in the database: {}",
            record.horizon
        ))
    })?;
    let status = GoalStatus::from_storage(&record.status).ok_or_else(|| {
        PccError::Database(format!(
            "Invalid goal status stored in the database: {}",
            record.status
        ))
    })?;
    Ok(Goal {
        id,
        title: record.title,
        description: record.description,
        horizon,
        status,
        target_date: record
            .target_date
            .as_deref()
            .map(|value| parse_date(value, "goal target"))
            .transpose()?,
        completed_at: record
            .completed_at
            .as_deref()
            .map(|value| parse_timestamp(value, "goal completion"))
            .transpose()?,
        created_at: parse_timestamp(&record.created_at, "goal creation")?,
        updated_at: parse_timestamp(&record.updated_at, "goal update")?,
        milestones: Vec::new(),
    })
}

fn hydrate_milestone(record: MilestoneRecord) -> Result<Milestone> {
    Ok(Milestone {
        id: parse_id::<MilestoneId>(&record.id, "milestone")?,
        goal_id: parse_id::<GoalId>(&record.goal_id, "milestone goal")?,
        title: record.title,
        due_date: record
            .due_date
            .as_deref()
            .map(|value| parse_date(value, "milestone due"))
            .transpose()?,
        completed_at: record
            .completed_at
            .as_deref()
            .map(|value| parse_timestamp(value, "milestone completion"))
            .transpose()?,
        position: record.position,
        created_at: parse_timestamp(&record.created_at, "milestone creation")?,
        updated_at: parse_timestamp(&record.updated_at, "milestone update")?,
    })
}

fn parse_id<T: FromStr<Err = uuid::Error>>(value: &str, field: &str) -> Result<T> {
    value.parse().map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} identifier stored in the database: {error}"
        ))
    })
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} date stored in the database: {error}"
        ))
    })
}

fn goal_error(operation: &str, error: rusqlite::Error) -> PccError {
    let message = error.to_string();
    if message.contains("FOREIGN KEY constraint failed") {
        return PccError::validation(
            "The linked goal or task no longer exists. Refresh and try again.",
        );
    }
    PccError::Database(format!("{operation}: {error}"))
}
