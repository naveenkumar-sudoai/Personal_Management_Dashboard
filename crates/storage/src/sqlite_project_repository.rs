//! SQLite implementation of the project repository boundary.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_life::{
    PausedProjectTimer, Project, ProjectId, ProjectMilestone, ProjectMilestoneId,
    ProjectRepository, ProjectSession, ProjectSessionId, ProjectStatus, ProjectWrapUp,
};
use pcc_tasks::TaskId;
use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};

use crate::database::Database;
use crate::time::{format_timestamp, parse_timestamp};

const PROJECT_SELECT: &str = "SELECT id, name, description, status, start_date, target_date, \
                              repo_path, notes, created_at, updated_at, completed_at \
                              FROM projects";
const MILESTONE_SELECT: &str = "SELECT id, project_id, title, notes, due_date, completed_at, \
                                created_at, updated_at FROM project_milestones";
const SESSION_SELECT: &str = "SELECT id, project_id, started_at, ended_at, note \
                              FROM project_sessions";
const WRAPUP_SELECT: &str = "SELECT project_id, project_name, start_date, target_date, \
                              completed_at, created_at, updated_at, total_seconds, session_count, \
                              active_days, first_session_at, last_session_at, \
                              longest_session_seconds, milestones_total, milestones_completed, \
                              tasks_total, tasks_completed, note FROM project_wrapups";

/// SQLite project repository.
#[derive(Clone, Debug)]
pub struct SqliteProjectRepository {
    database: Database,
}

impl SqliteProjectRepository {
    /// Create a repository over the shared application database.
    pub fn new(database: Database) -> Self {
        Self { database }
    }

    fn load_milestones(
        connection: &Connection,
        project_id: ProjectId,
    ) -> Result<Vec<ProjectMilestone>> {
        let mut statement = connection
            .prepare(&format!(
                "{MILESTONE_SELECT} WHERE project_id = ?1 \
                 ORDER BY due_date IS NULL, due_date, created_at"
            ))
            .map_err(|error| PccError::Database(format!("Prepare project milestones: {error}")))?;
        let rows = statement
            .query_map([project_id.to_string()], milestone_record)
            .map_err(|error| PccError::Database(format!("Query project milestones: {error}")))?;
        let mut milestones = Vec::new();
        for row in rows {
            milestones.push(hydrate_milestone(row.map_err(|error| {
                PccError::Database(format!("Read project milestone: {error}"))
            })?)?);
        }
        Ok(milestones)
    }

    fn hydrate_project(connection: &Connection, record: ProjectRecord) -> Result<Project> {
        let milestones = Self::load_milestones(connection, record.id)?;
        Ok(Project {
            id: record.id,
            name: record.name,
            description: record.description,
            status: ProjectStatus::from_storage(&record.status).ok_or_else(|| {
                PccError::Database(format!("Invalid project status stored: {}", record.status))
            })?,
            start_date: record
                .start_date
                .as_deref()
                .map(|date| parse_date(date, "project start"))
                .transpose()?,
            target_date: record
                .target_date
                .as_deref()
                .map(|date| parse_date(date, "project target"))
                .transpose()?,
            repo_path: record.repo_path,
            notes: record.notes,
            milestones,
            created_at: parse_timestamp(&record.created_at, "project creation")?,
            updated_at: parse_timestamp(&record.updated_at, "project update")?,
            completed_at: record
                .completed_at
                .as_deref()
                .map(|value| parse_timestamp(value, "project completion"))
                .transpose()?,
        })
    }

    fn projects_from_query(
        connection: &Connection,
        sql: &str,
        parameter: Option<&str>,
    ) -> Result<Vec<Project>> {
        let mut statement = connection
            .prepare(sql)
            .map_err(|error| PccError::Database(format!("Prepare project list: {error}")))?;
        let mut projects = Vec::new();
        if let Some(parameter) = parameter {
            let rows = statement
                .query_map([parameter], project_record)
                .map_err(|error| PccError::Database(format!("Query projects: {error}")))?;
            for row in rows {
                projects.push(SqliteProjectRepository::hydrate_project(
                    connection,
                    row.map_err(|error| PccError::Database(format!("Read project: {error}")))?,
                )?);
            }
        } else {
            let rows = statement
                .query_map([], project_record)
                .map_err(|error| PccError::Database(format!("Query projects: {error}")))?;
            for row in rows {
                projects.push(SqliteProjectRepository::hydrate_project(
                    connection,
                    row.map_err(|error| PccError::Database(format!("Read project: {error}")))?,
                )?);
            }
        }
        Ok(projects)
    }
}

impl ProjectRepository for SqliteProjectRepository {
    fn projects(&self) -> Result<Vec<Project>> {
        let connection = self.database.lock()?;
        Self::projects_from_query(
            &connection,
            &format!(
                "{PROJECT_SELECT} ORDER BY CASE status \
                 WHEN 'active' THEN 0 WHEN 'paused' THEN 1 WHEN 'completed' THEN 2 ELSE 3 END, \
                 updated_at DESC"
            ),
            None,
        )
    }

    fn project(&self, id: ProjectId) -> Result<Option<Project>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{PROJECT_SELECT} WHERE id = ?1"),
                [id.to_string()],
                project_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read project: {error}")))?;
        record
            .map(|record| Self::hydrate_project(&connection, record))
            .transpose()
    }

    fn save_project(&self, project: &Project) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO projects \
                    (id, name, description, status, start_date, target_date, repo_path, notes, \
                     created_at, updated_at, completed_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
                 ON CONFLICT(id) DO UPDATE SET \
                    name = excluded.name, description = excluded.description, \
                    status = excluded.status, start_date = excluded.start_date, \
                    target_date = excluded.target_date, repo_path = excluded.repo_path, \
                    notes = excluded.notes, updated_at = excluded.updated_at, \
                    completed_at = excluded.completed_at",
                params![
                    project.id.to_string(),
                    project.name,
                    project.description,
                    project.status.as_str(),
                    project.start_date.map(|date| date.to_string()),
                    project.target_date.map(|date| date.to_string()),
                    project.repo_path,
                    project.notes,
                    format_timestamp(&project.created_at),
                    format_timestamp(&project.updated_at),
                    project
                        .completed_at
                        .map(|timestamp| format_timestamp(&timestamp)),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save project: {error}")))?;
        Ok(())
    }

    fn delete_project(&self, id: ProjectId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM projects WHERE id = ?1", [id.to_string()])
            .map_err(|error| PccError::Database(format!("Delete project: {error}")))?;
        Ok(())
    }

    fn milestone(&self, id: ProjectMilestoneId) -> Result<Option<ProjectMilestone>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{MILESTONE_SELECT} WHERE id = ?1"),
                [id.to_string()],
                milestone_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read project milestone: {error}")))?;
        record.map(hydrate_milestone).transpose()
    }

    fn save_milestone(&self, milestone: &ProjectMilestone) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO project_milestones \
                    (id, project_id, title, notes, due_date, completed_at, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
                 ON CONFLICT(id) DO UPDATE SET \
                    title = excluded.title, notes = excluded.notes, \
                    due_date = excluded.due_date, completed_at = excluded.completed_at, \
                    updated_at = excluded.updated_at",
                params![
                    milestone.id.to_string(),
                    milestone.project_id.to_string(),
                    milestone.title,
                    milestone.notes,
                    milestone.due_date.map(|date| date.to_string()),
                    milestone
                        .completed_at
                        .map(|timestamp| format_timestamp(&timestamp)),
                    format_timestamp(&milestone.created_at),
                    format_timestamp(&milestone.updated_at),
                ],
            )
            .map_err(|error| PccError::Database(format!("Save project milestone: {error}")))?;
        Ok(())
    }

    fn delete_milestone(&self, id: ProjectMilestoneId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM project_milestones WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete project milestone: {error}")))?;
        Ok(())
    }

    fn sessions(&self, project_id: ProjectId) -> Result<Vec<ProjectSession>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare(&format!(
                "{SESSION_SELECT} WHERE project_id = ?1 ORDER BY started_at DESC"
            ))
            .map_err(|error| PccError::Database(format!("Prepare project sessions: {error}")))?;
        let rows = statement
            .query_map([project_id.to_string()], session_record)
            .map_err(|error| PccError::Database(format!("Query project sessions: {error}")))?;
        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(hydrate_session(row.map_err(|error| {
                PccError::Database(format!("Read project session: {error}"))
            })?)?);
        }
        Ok(sessions)
    }

    fn active_session(&self) -> Result<Option<ProjectSession>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{SESSION_SELECT} WHERE ended_at IS NULL LIMIT 1"),
                [],
                session_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read active session: {error}")))?;
        record.map(hydrate_session).transpose()
    }

    fn paused_timer(&self) -> Result<Option<PausedProjectTimer>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                "SELECT project_id, paused_at, note FROM project_paused_timers WHERE id = 1",
                [],
                |row| {
                    let project_id: String = row.get(0)?;
                    Ok((
                        project_id,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read paused project timer: {error}")))?;
        record
            .map(|(project_id, paused_at, note)| {
                Ok(PausedProjectTimer {
                    project_id: project_id.parse().map_err(|error| {
                        PccError::Database(format!("Invalid paused project id: {error}"))
                    })?,
                    paused_at: parse_timestamp(&paused_at, "paused timer")?,
                    note,
                })
            })
            .transpose()
    }

    fn save_paused_timer(&self, paused: &PausedProjectTimer) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO project_paused_timers (id, project_id, paused_at, note) \
                 VALUES (1, ?1, ?2, ?3) \
                 ON CONFLICT(id) DO UPDATE SET project_id = excluded.project_id, \
                    paused_at = excluded.paused_at, note = excluded.note",
                params![
                    paused.project_id.to_string(),
                    format_timestamp(&paused.paused_at),
                    paused.note,
                ],
            )
            .map_err(|error| PccError::Database(format!("Save paused project timer: {error}")))?;
        Ok(())
    }

    fn clear_paused_timer(&self) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute("DELETE FROM project_paused_timers WHERE id = 1", [])
            .map_err(|error| PccError::Database(format!("Clear paused project timer: {error}")))?;
        Ok(())
    }

    fn save_session(&self, session: &ProjectSession) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO project_sessions (id, project_id, started_at, ended_at, note) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT(id) DO UPDATE SET \
                    started_at = excluded.started_at, ended_at = excluded.ended_at, \
                    note = excluded.note",
                params![
                    session.id.to_string(),
                    session.project_id.to_string(),
                    format_timestamp(&session.started_at),
                    session
                        .ended_at
                        .map(|timestamp| format_timestamp(&timestamp)),
                    session.note,
                ],
            )
            .map_err(|error| PccError::Database(format!("Save project session: {error}")))?;
        Ok(())
    }

    fn delete_session(&self, id: ProjectSessionId) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "DELETE FROM project_sessions WHERE id = ?1",
                [id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Delete project session: {error}")))?;
        Ok(())
    }

    fn linked_tasks(&self, project_id: ProjectId) -> Result<Vec<TaskId>> {
        let connection = self.database.lock()?;
        let mut statement = connection
            .prepare("SELECT task_id FROM project_tasks WHERE project_id = ?1 ORDER BY created_at")
            .map_err(|error| PccError::Database(format!("Prepare project tasks: {error}")))?;
        let rows = statement
            .query_map([project_id.to_string()], |row| row.get::<_, String>(0))
            .map_err(|error| PccError::Database(format!("Query project tasks: {error}")))?;
        let mut tasks = Vec::new();
        for row in rows {
            let raw = row
                .map_err(|error| PccError::Database(format!("Read project task link: {error}")))?;
            let task = raw.parse().map_err(|error| {
                PccError::Database(format!("Invalid project task identifier: {error}"))
            })?;
            tasks.push(task);
        }
        Ok(tasks)
    }

    fn set_task_project(
        &self,
        task_id: TaskId,
        project_id: Option<ProjectId>,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let connection = self.database.lock()?;
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| PccError::Database(format!("Start task project update: {error}")))?;
        transaction
            .execute(
                "DELETE FROM project_tasks WHERE task_id = ?1",
                [task_id.to_string()],
            )
            .map_err(|error| PccError::Database(format!("Clear task project: {error}")))?;
        if let Some(project_id) = project_id {
            transaction
                .execute(
                    "INSERT INTO project_tasks (project_id, task_id, created_at) \
                     VALUES (?1, ?2, ?3)",
                    params![
                        project_id.to_string(),
                        task_id.to_string(),
                        format_timestamp(&now)
                    ],
                )
                .map_err(|error| PccError::Database(format!("Assign task to project: {error}")))?;
        }
        transaction
            .commit()
            .map_err(|error| PccError::Database(format!("Commit task project update: {error}")))?;
        Ok(())
    }

    fn linked_task_stats(&self, project_id: ProjectId) -> Result<(u32, u32)> {
        let connection = self.database.lock()?;
        let (total, completed): (i64, i64) = connection
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(CASE WHEN t.completed_at IS NOT NULL THEN 1 ELSE 0 END), 0) \
                 FROM project_tasks pt JOIN tasks t ON t.id = pt.task_id \
                 WHERE pt.project_id = ?1",
                [project_id.to_string()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|error| PccError::Database(format!("Count project tasks: {error}")))?;
        Ok((
            u32::try_from(total.max(0)).unwrap_or(u32::MAX),
            u32::try_from(completed.max(0)).unwrap_or(u32::MAX),
        ))
    }

    fn wrapup(&self, project_id: ProjectId) -> Result<Option<ProjectWrapUp>> {
        let connection = self.database.lock()?;
        let record = connection
            .query_row(
                &format!("{WRAPUP_SELECT} WHERE project_id = ?1"),
                [project_id.to_string()],
                wrapup_record,
            )
            .optional()
            .map_err(|error| PccError::Database(format!("Read project wrap-up: {error}")))?;
        record.map(hydrate_wrapup).transpose()
    }

    fn save_wrapup(&self, wrapup: &ProjectWrapUp) -> Result<()> {
        let connection = self.database.lock()?;
        connection
            .execute(
                "INSERT INTO project_wrapups \
                    (project_id, project_name, start_date, target_date, completed_at, created_at, \
                     updated_at, total_seconds, session_count, active_days, first_session_at, \
                     last_session_at, longest_session_seconds, milestones_total, \
                     milestones_completed, tasks_total, tasks_completed, note) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18) \
                 ON CONFLICT(project_id) DO UPDATE SET \
                    project_name = excluded.project_name, start_date = excluded.start_date, \
                    target_date = excluded.target_date, completed_at = excluded.completed_at, \
                    updated_at = excluded.updated_at, total_seconds = excluded.total_seconds, \
                    session_count = excluded.session_count, active_days = excluded.active_days, \
                    first_session_at = excluded.first_session_at, \
                    last_session_at = excluded.last_session_at, \
                    longest_session_seconds = excluded.longest_session_seconds, \
                    milestones_total = excluded.milestones_total, \
                    milestones_completed = excluded.milestones_completed, \
                    tasks_total = excluded.tasks_total, tasks_completed = excluded.tasks_completed, \
                    note = excluded.note",
                params![
                    wrapup.project_id.to_string(),
                    wrapup.project_name,
                    wrapup.start_date.map(|date| date.to_string()),
                    wrapup.target_date.map(|date| date.to_string()),
                    format_timestamp(&wrapup.completed_at),
                    format_timestamp(&wrapup.created_at),
                    format_timestamp(&wrapup.updated_at),
                    wrapup.total_seconds,
                    i64::from(wrapup.session_count),
                    i64::from(wrapup.active_days),
                    wrapup.first_session_at.map(|at| format_timestamp(&at)),
                    wrapup.last_session_at.map(|at| format_timestamp(&at)),
                    wrapup.longest_session_seconds,
                    i64::from(wrapup.milestones_total),
                    i64::from(wrapup.milestones_completed),
                    i64::from(wrapup.tasks_total),
                    i64::from(wrapup.tasks_completed),
                    wrapup.note,
                ],
            )
            .map_err(|error| PccError::Database(format!("Save project wrap-up: {error}")))?;
        Ok(())
    }

    fn projects_for_task(&self, task_id: TaskId) -> Result<Vec<Project>> {
        let connection = self.database.lock()?;
        let ids: Vec<String> = {
            let mut statement = connection
                .prepare(
                    "SELECT project_id FROM project_tasks WHERE task_id = ?1 ORDER BY created_at",
                )
                .map_err(|error| PccError::Database(format!("Prepare task projects: {error}")))?;
            let rows = statement
                .query_map([task_id.to_string()], |row| row.get::<_, String>(0))
                .map_err(|error| PccError::Database(format!("Query task projects: {error}")))?;
            let mut ids = Vec::new();
            for row in rows {
                ids.push(row.map_err(|error| {
                    PccError::Database(format!("Read task project link: {error}"))
                })?);
            }
            ids
        };
        drop(connection);
        let mut projects = Vec::new();
        for id in ids {
            let project_id: ProjectId = id.parse().map_err(|error| {
                PccError::Database(format!("Invalid project identifier: {error}"))
            })?;
            if let Some(project) = self.project(project_id)? {
                projects.push(project);
            }
        }
        Ok(projects)
    }
}

#[derive(Debug)]
struct ProjectRecord {
    id: ProjectId,
    name: String,
    description: String,
    status: String,
    start_date: Option<String>,
    target_date: Option<String>,
    repo_path: String,
    notes: String,
    created_at: String,
    updated_at: String,
    completed_at: Option<String>,
}

fn project_record(row: &Row<'_>) -> rusqlite::Result<ProjectRecord> {
    let id: String = row.get("id")?;
    Ok(ProjectRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        name: row.get("name")?,
        description: row.get("description")?,
        status: row.get("status")?,
        start_date: row.get("start_date")?,
        target_date: row.get("target_date")?,
        repo_path: row.get("repo_path")?,
        notes: row.get("notes")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        completed_at: row.get("completed_at")?,
    })
}

#[derive(Debug)]
struct MilestoneRecord {
    id: ProjectMilestoneId,
    project_id: ProjectId,
    title: String,
    notes: String,
    due_date: Option<String>,
    completed_at: Option<String>,
    created_at: String,
    updated_at: String,
}

fn milestone_record(row: &Row<'_>) -> rusqlite::Result<MilestoneRecord> {
    let id: String = row.get("id")?;
    let project_id: String = row.get("project_id")?;
    Ok(MilestoneRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        project_id: project_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        title: row.get("title")?,
        notes: row.get("notes")?,
        due_date: row.get("due_date")?,
        completed_at: row.get("completed_at")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}

fn hydrate_milestone(record: MilestoneRecord) -> Result<ProjectMilestone> {
    Ok(ProjectMilestone {
        id: record.id,
        project_id: record.project_id,
        title: record.title,
        notes: record.notes,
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
        created_at: parse_timestamp(&record.created_at, "milestone creation")?,
        updated_at: parse_timestamp(&record.updated_at, "milestone update")?,
    })
}

#[derive(Debug)]
struct SessionRecord {
    id: ProjectSessionId,
    project_id: ProjectId,
    started_at: String,
    ended_at: Option<String>,
    note: String,
}

fn session_record(row: &Row<'_>) -> rusqlite::Result<SessionRecord> {
    let id: String = row.get("id")?;
    let project_id: String = row.get("project_id")?;
    Ok(SessionRecord {
        id: id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(0, Type::Text, Box::new(error))
        })?,
        project_id: project_id.parse().map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(1, Type::Text, Box::new(error))
        })?,
        started_at: row.get("started_at")?,
        ended_at: row.get("ended_at")?,
        note: row.get("note")?,
    })
}

fn hydrate_session(record: SessionRecord) -> Result<ProjectSession> {
    Ok(ProjectSession {
        id: record.id,
        project_id: record.project_id,
        started_at: parse_timestamp(&record.started_at, "session start")?,
        ended_at: record
            .ended_at
            .as_deref()
            .map(|value| parse_timestamp(value, "session end"))
            .transpose()?,
        note: record.note,
    })
}

struct WrapUpRecord {
    project_id: String,
    project_name: String,
    start_date: Option<String>,
    target_date: Option<String>,
    completed_at: String,
    created_at: String,
    updated_at: String,
    total_seconds: i64,
    session_count: i64,
    active_days: i64,
    first_session_at: Option<String>,
    last_session_at: Option<String>,
    longest_session_seconds: i64,
    milestones_total: i64,
    milestones_completed: i64,
    tasks_total: i64,
    tasks_completed: i64,
    note: String,
}

fn wrapup_record(row: &Row<'_>) -> rusqlite::Result<WrapUpRecord> {
    Ok(WrapUpRecord {
        project_id: row.get(0)?,
        project_name: row.get(1)?,
        start_date: row.get(2)?,
        target_date: row.get(3)?,
        completed_at: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        total_seconds: row.get(7)?,
        session_count: row.get(8)?,
        active_days: row.get(9)?,
        first_session_at: row.get(10)?,
        last_session_at: row.get(11)?,
        longest_session_seconds: row.get(12)?,
        milestones_total: row.get(13)?,
        milestones_completed: row.get(14)?,
        tasks_total: row.get(15)?,
        tasks_completed: row.get(16)?,
        note: row.get(17)?,
    })
}

fn hydrate_wrapup(record: WrapUpRecord) -> Result<ProjectWrapUp> {
    Ok(ProjectWrapUp {
        project_id: record.project_id.parse().map_err(|error| {
            PccError::Database(format!("Invalid wrap-up project identifier: {error}"))
        })?,
        project_name: record.project_name,
        start_date: record
            .start_date
            .as_deref()
            .map(|date| parse_date(date, "wrap-up start"))
            .transpose()?,
        target_date: record
            .target_date
            .as_deref()
            .map(|date| parse_date(date, "wrap-up target"))
            .transpose()?,
        completed_at: parse_timestamp(&record.completed_at, "wrap-up completion")?,
        created_at: parse_timestamp(&record.created_at, "wrap-up creation")?,
        updated_at: parse_timestamp(&record.updated_at, "wrap-up update")?,
        total_seconds: record.total_seconds,
        session_count: u32::try_from(record.session_count).unwrap_or(u32::MAX),
        active_days: u32::try_from(record.active_days).unwrap_or(u32::MAX),
        first_session_at: record
            .first_session_at
            .as_deref()
            .map(|value| parse_timestamp(value, "wrap-up first session"))
            .transpose()?,
        last_session_at: record
            .last_session_at
            .as_deref()
            .map(|value| parse_timestamp(value, "wrap-up last session"))
            .transpose()?,
        longest_session_seconds: record.longest_session_seconds,
        milestones_total: u32::try_from(record.milestones_total).unwrap_or(u32::MAX),
        milestones_completed: u32::try_from(record.milestones_completed).unwrap_or(u32::MAX),
        tasks_total: u32::try_from(record.tasks_total).unwrap_or(u32::MAX),
        tasks_completed: u32::try_from(record.tasks_completed).unwrap_or(u32::MAX),
        note: record.note,
    })
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|error| {
        PccError::Database(format!(
            "Invalid {field} date stored in the database: {error}"
        ))
    })
}
