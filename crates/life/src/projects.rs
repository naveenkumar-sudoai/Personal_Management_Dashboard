//! Local projects, milestones, read-only Git subject paths, timers and task links.

use std::collections::HashSet;

use chrono::{DateTime, Duration, Local, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_tasks::TaskId;
use serde::{Deserialize, Serialize};

use crate::ids::{ProjectId, ProjectMilestoneId, ProjectSessionId};

/// Maximum project name length.
pub const MAX_PROJECT_NAME_CHARS: usize = 200;
/// Maximum project description length.
pub const MAX_PROJECT_DESCRIPTION_CHARS: usize = 20_000;
/// Maximum project notes length.
pub const MAX_PROJECT_NOTES_CHARS: usize = 200_000;
/// Maximum repository path length.
pub const MAX_PROJECT_REPO_PATH_CHARS: usize = 1_000;
/// Maximum project milestones.
pub const MAX_PROJECT_MILESTONES: usize = 200;
/// Maximum session note length.
pub const MAX_SESSION_NOTE_CHARS: usize = 4_000;

/// Lifecycle state of a project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectStatus {
    /// Currently being worked on.
    #[default]
    Active,
    /// Deliberately paused.
    Paused,
    /// Finished.
    Completed,
    /// Kept for reference.
    Archived,
}

impl ProjectStatus {
    /// Every status in display order.
    pub const ALL: [Self; 4] = [Self::Active, Self::Paused, Self::Completed, Self::Archived];

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Paused => "Paused",
            Self::Completed => "Completed",
            Self::Archived => "Archived",
        }
    }

    /// Stable database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Archived => "archived",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "paused" => Some(Self::Paused),
            "completed" => Some(Self::Completed),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

/// A project milestone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectMilestone {
    /// Identifier.
    pub id: ProjectMilestoneId,
    /// Owning project.
    pub project_id: ProjectId,
    /// Required title.
    pub title: String,
    /// Optional notes.
    pub notes: String,
    /// Optional target date.
    pub due_date: Option<NaiveDate>,
    /// Completion timestamp, if done.
    pub completed_at: Option<DateTime<Utc>>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

impl ProjectMilestone {
    /// Whether this milestone is complete.
    pub fn is_completed(&self) -> bool {
        self.completed_at.is_some()
    }
}

/// User-entered milestone fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectMilestoneDraft {
    /// Required title.
    pub title: String,
    /// Optional notes.
    pub notes: String,
    /// Optional target date.
    pub due_date: Option<NaiveDate>,
}

/// A tracked work session. `ended_at == None` means the timer is running.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSession {
    /// Identifier.
    pub id: ProjectSessionId,
    /// Owning project.
    pub project_id: ProjectId,
    /// Session start in UTC.
    pub started_at: DateTime<Utc>,
    /// Session end in UTC, or `None` while the timer runs.
    pub ended_at: Option<DateTime<Utc>>,
    /// Optional note.
    pub note: String,
}

impl ProjectSession {
    /// Whether this session is currently running.
    pub fn is_active(&self) -> bool {
        self.ended_at.is_none()
    }

    /// Duration for the completed part of the session, if it has ended and is valid.
    pub fn duration(&self) -> Option<Duration> {
        self.ended_at
            .map(|ended_at| ended_at.signed_duration_since(self.started_at))
            .filter(|duration| *duration >= Duration::zero())
    }
}

/// A paused project timer. Starting/resuming creates a fresh session segment;
/// pausing ends the current segment and remembers the project/note.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PausedProjectTimer {
    /// Project that was being timed.
    pub project_id: ProjectId,
    /// When the timer was paused.
    pub paused_at: DateTime<Utc>,
    /// Note carried into the resumed session.
    pub note: String,
}

/// A complete project aggregate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Identifier.
    pub id: ProjectId,
    /// Required name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Lifecycle status.
    pub status: ProjectStatus,
    /// Optional start date.
    pub start_date: Option<NaiveDate>,
    /// Optional target date.
    pub target_date: Option<NaiveDate>,
    /// Optional filesystem path to a Git repository (inspected read-only).
    pub repo_path: String,
    /// Optional Markdown notes.
    pub notes: String,
    /// Milestones in due-date/creation order.
    pub milestones: Vec<ProjectMilestone>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
    /// Completion timestamp, if completed.
    pub completed_at: Option<DateTime<Utc>>,
}

impl Project {
    /// Number of completed milestones.
    pub fn completed_milestones(&self) -> usize {
        self.milestones
            .iter()
            .filter(|milestone| milestone.is_completed())
            .count()
    }
}

/// A frozen snapshot of a finished project. Stats are captured when the project
/// moves to `Completed`, so later session, task or milestone edits do not rewrite
/// the report.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectWrapUp {
    /// Owning project; one current wrap-up per project.
    pub project_id: ProjectId,
    /// Project name at completion time.
    pub project_name: String,
    /// Optional project start date.
    pub start_date: Option<NaiveDate>,
    /// Optional target date.
    pub target_date: Option<NaiveDate>,
    /// When the project was marked complete.
    pub completed_at: DateTime<Utc>,
    /// When this snapshot was captured.
    pub created_at: DateTime<Utc>,
    /// Last note/timestamp edit.
    pub updated_at: DateTime<Utc>,
    /// Total tracked seconds across closed sessions.
    pub total_seconds: i64,
    /// Number of tracked sessions.
    pub session_count: u32,
    /// Number of local dates with tracked time.
    pub active_days: u32,
    /// First tracked session start.
    pub first_session_at: Option<DateTime<Utc>>,
    /// Most recent tracked session end (or start for invalid/zero sessions).
    pub last_session_at: Option<DateTime<Utc>>,
    /// Longest single session.
    pub longest_session_seconds: i64,
    /// Total milestones at completion.
    pub milestones_total: u32,
    /// Completed milestones at completion.
    pub milestones_completed: u32,
    /// Linked tasks at completion.
    pub tasks_total: u32,
    /// Completed linked tasks at completion.
    pub tasks_completed: u32,
    /// User's closing note.
    pub note: String,
}

impl ProjectWrapUp {
    /// Mean tracked seconds per session, or zero.
    pub fn average_session_seconds(&self) -> i64 {
        if self.session_count == 0 {
            0
        } else {
            self.total_seconds / i64::from(self.session_count)
        }
    }

    /// Calendar days from the project start (or first tracked day) to completion.
    pub fn calendar_span_days(&self) -> Option<i64> {
        let start = self.start_date.or_else(|| {
            self.first_session_at
                .map(|at| at.with_timezone(&Local).date_naive())
        })?;
        let end = self.completed_at.with_timezone(&Local).date_naive();
        Some((end - start).num_days().max(0))
    }

    /// Task completion percentage, 0–100.
    pub fn task_completion_percent(&self) -> u8 {
        if self.tasks_total == 0 {
            0
        } else {
            ((u64::from(self.tasks_completed) * 100) / u64::from(self.tasks_total)) as u8
        }
    }
}

/// User-entered project fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectDraft {
    /// Required name.
    pub name: String,
    /// Short description.
    pub description: String,
    /// Lifecycle status.
    pub status: ProjectStatus,
    /// Optional start date.
    pub start_date: Option<NaiveDate>,
    /// Optional target date.
    pub target_date: Option<NaiveDate>,
    /// Optional git repository path.
    pub repo_path: String,
    /// Optional Markdown notes.
    pub notes: String,
}

impl ProjectDraft {
    /// Start a new active project.
    pub fn new() -> Self {
        Self {
            name: String::new(),
            description: String::new(),
            status: ProjectStatus::Active,
            start_date: None,
            target_date: None,
            repo_path: String::new(),
            notes: String::new(),
        }
    }
}

impl Default for ProjectDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// Project list filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectFilter {
    /// Case-insensitive name/description/search.
    pub search: String,
    /// Status filter, or `None` for every status.
    pub status: Option<ProjectStatus>,
}

/// Persistence operations for projects, milestones, sessions and task links.
pub trait ProjectRepository: Send + Sync {
    /// All projects with milestones.
    fn projects(&self) -> Result<Vec<Project>>;
    /// Look up one project.
    fn project(&self, id: ProjectId) -> Result<Option<Project>>;
    /// Insert or update project fields.
    fn save_project(&self, project: &Project) -> Result<()>;
    /// Delete a project and its milestones, sessions and task links.
    fn delete_project(&self, id: ProjectId) -> Result<()>;
    /// Look up one milestone.
    fn milestone(&self, id: ProjectMilestoneId) -> Result<Option<ProjectMilestone>>;
    /// Insert or update a milestone.
    fn save_milestone(&self, milestone: &ProjectMilestone) -> Result<()>;
    /// Delete a milestone.
    fn delete_milestone(&self, id: ProjectMilestoneId) -> Result<()>;
    /// Sessions for a project, newest first.
    fn sessions(&self, project_id: ProjectId) -> Result<Vec<ProjectSession>>;
    /// The single currently active timer, if any.
    fn active_session(&self) -> Result<Option<ProjectSession>>;
    /// Paused timer, if one exists.
    fn paused_timer(&self) -> Result<Option<PausedProjectTimer>>;
    /// Insert or update the paused timer.
    fn save_paused_timer(&self, paused: &PausedProjectTimer) -> Result<()>;
    /// Remove the paused timer.
    fn clear_paused_timer(&self) -> Result<()>;
    /// Insert or update a session.
    fn save_session(&self, session: &ProjectSession) -> Result<()>;
    /// Delete a session.
    fn delete_session(&self, id: ProjectSessionId) -> Result<()>;
    /// Task identifiers linked to a project.
    fn linked_tasks(&self, project_id: ProjectId) -> Result<Vec<TaskId>>;
    /// Replace a task's project links with zero or one project atomically.
    fn set_task_project(
        &self,
        task_id: TaskId,
        project_id: Option<ProjectId>,
        now: DateTime<Utc>,
    ) -> Result<()>;
    /// Projects linked to a task.
    fn projects_for_task(&self, task_id: TaskId) -> Result<Vec<Project>>;
    /// Total and completed linked-task counts for a project.
    fn linked_task_stats(&self, project_id: ProjectId) -> Result<(u32, u32)>;
    /// Current frozen wrap-up, if any.
    fn wrapup(&self, project_id: ProjectId) -> Result<Option<ProjectWrapUp>>;
    /// Insert or replace the frozen wrap-up.
    fn save_wrapup(&self, wrapup: &ProjectWrapUp) -> Result<()>;
}

/// Project validation, lifecycle, milestone, timer and task-link operations.
#[derive(Clone, Debug)]
pub struct ProjectService<R> {
    repository: R,
}

impl<R: ProjectRepository> ProjectService<R> {
    /// Wrap a project repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// Projects matching the filter, with active first.
    pub fn projects(&self, filter: &ProjectFilter) -> Result<Vec<Project>> {
        let search = filter.search.trim().to_lowercase();
        let mut projects = self.repository.projects()?;
        projects.retain(|project| {
            filter.status.is_none_or(|status| project.status == status)
                && (search.is_empty()
                    || project.name.to_lowercase().contains(&search)
                    || project.description.to_lowercase().contains(&search)
                    || project.notes.to_lowercase().contains(&search))
        });
        projects.sort_by(|left, right| {
            status_order(left.status)
                .cmp(&status_order(right.status))
                .then_with(|| right.updated_at.cmp(&left.updated_at))
        });
        Ok(projects)
    }

    /// Look up one project.
    pub fn project(&self, id: ProjectId) -> Result<Option<Project>> {
        self.repository.project(id)
    }

    /// Create a project.
    pub fn create_project(&self, draft: ProjectDraft, now: DateTime<Utc>) -> Result<Project> {
        let draft = normalize_project_draft(draft)?;
        let project = Project {
            id: ProjectId::new(),
            name: draft.name,
            description: draft.description,
            status: draft.status,
            start_date: draft.start_date,
            target_date: draft.target_date,
            repo_path: draft.repo_path,
            notes: draft.notes,
            milestones: Vec::new(),
            created_at: now,
            updated_at: now,
            completed_at: (draft.status == ProjectStatus::Completed).then_some(now),
        };
        self.repository.save_project(&project)?;
        if project.status == ProjectStatus::Completed {
            self.capture_wrapup(&project, now)?;
        }
        Ok(project)
    }

    /// Update project fields.
    pub fn update_project(
        &self,
        id: ProjectId,
        draft: ProjectDraft,
        now: DateTime<Utc>,
    ) -> Result<Project> {
        let draft = normalize_project_draft(draft)?;
        let existing = self
            .repository
            .project(id)?
            .ok_or_else(|| PccError::not_found("That project no longer exists."))?;
        let updated = Project {
            name: draft.name,
            description: draft.description,
            status: draft.status,
            start_date: draft.start_date,
            target_date: draft.target_date,
            repo_path: draft.repo_path,
            notes: draft.notes,
            updated_at: now,
            completed_at: completed_at_for_status(existing.completed_at, draft.status, now),
            ..existing
        };
        self.repository.save_project(&updated)?;
        if existing.status != ProjectStatus::Completed && updated.status == ProjectStatus::Completed
        {
            self.capture_wrapup(&updated, now)?;
        }
        Ok(updated)
    }

    /// Change project status.
    pub fn set_status(
        &self,
        id: ProjectId,
        status: ProjectStatus,
        now: DateTime<Utc>,
    ) -> Result<Project> {
        let existing = self
            .repository
            .project(id)?
            .ok_or_else(|| PccError::not_found("That project no longer exists."))?;
        let updated = Project {
            status,
            updated_at: now,
            completed_at: completed_at_for_status(existing.completed_at, status, now),
            ..existing
        };
        self.repository.save_project(&updated)?;
        if existing.status != ProjectStatus::Completed && status == ProjectStatus::Completed {
            self.capture_wrapup(&updated, now)?;
        }
        Ok(updated)
    }

    /// The current frozen wrap-up, if one has been captured.
    pub fn wrapup(&self, project_id: ProjectId) -> Result<Option<ProjectWrapUp>> {
        self.repository.wrapup(project_id)
    }

    /// Load the wrap-up, creating one for a legacy completed project that has
    /// none yet (for example a project completed before migration 15).
    pub fn ensure_wrapup(
        &self,
        project_id: ProjectId,
        now: DateTime<Utc>,
    ) -> Result<Option<ProjectWrapUp>> {
        if let Some(wrapup) = self.repository.wrapup(project_id)? {
            return Ok(Some(wrapup));
        }
        let Some(project) = self.project(project_id)? else {
            return Ok(None);
        };
        if project.status != ProjectStatus::Completed {
            return Ok(None);
        }
        self.capture_wrapup(&project, now)?;
        self.repository.wrapup(project_id)
    }

    /// Replace the closing note on the frozen wrap-up.
    pub fn set_wrapup_note(
        &self,
        project_id: ProjectId,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<ProjectWrapUp> {
        let mut wrapup = self
            .repository
            .wrapup(project_id)?
            .ok_or_else(|| PccError::not_found("This project has no wrap-up yet."))?;
        let note = note.trim();
        if note.chars().count() > 20_000 {
            return Err(PccError::validation(
                "The wrap-up note must be 20,000 characters or fewer.",
            ));
        }
        wrapup.note = note.to_owned();
        wrapup.updated_at = now;
        self.repository.save_wrapup(&wrapup)?;
        Ok(wrapup)
    }

    /// Stop the project's timer, freeze its statistics and store the snapshot.
    fn capture_wrapup(&self, project: &Project, now: DateTime<Utc>) -> Result<()> {
        if let Some(active) = self.repository.active_session()?
            && active.project_id == project.id
        {
            // Reuse the normal stop path so duration validation stays in one place.
            let _ = self.stop_session(active.id, now)?;
        }
        if let Some(paused) = self.repository.paused_timer()?
            && paused.project_id == project.id
        {
            self.repository.clear_paused_timer()?;
        }
        let sessions = self.repository.sessions(project.id)?;
        let (tasks_total, tasks_completed) = self.repository.linked_task_stats(project.id)?;
        let wrapup = build_wrapup(project, &sessions, tasks_total, tasks_completed, now);
        self.repository.save_wrapup(&wrapup)
    }

    /// Delete a project.
    pub fn delete_project(&self, id: ProjectId) -> Result<()> {
        self.repository.delete_project(id)
    }

    /// Add a milestone.
    pub fn add_milestone(
        &self,
        project_id: ProjectId,
        draft: ProjectMilestoneDraft,
        now: DateTime<Utc>,
    ) -> Result<ProjectMilestone> {
        let draft = normalize_milestone_draft(draft)?;
        let project = self.require_project(project_id)?;
        if project.milestones.len() >= MAX_PROJECT_MILESTONES {
            return Err(PccError::validation(format!(
                "A project can have at most {MAX_PROJECT_MILESTONES} milestones."
            )));
        }
        let milestone = ProjectMilestone {
            id: ProjectMilestoneId::new(),
            project_id,
            title: draft.title,
            notes: draft.notes,
            due_date: draft.due_date,
            completed_at: None,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_milestone(&milestone)?;
        Ok(milestone)
    }

    /// Update a milestone.
    pub fn update_milestone(
        &self,
        id: ProjectMilestoneId,
        draft: ProjectMilestoneDraft,
        now: DateTime<Utc>,
    ) -> Result<ProjectMilestone> {
        let draft = normalize_milestone_draft(draft)?;
        let existing = self
            .repository
            .milestone(id)?
            .ok_or_else(|| PccError::not_found("That milestone no longer exists."))?;
        let updated = ProjectMilestone {
            title: draft.title,
            notes: draft.notes,
            due_date: draft.due_date,
            updated_at: now,
            ..existing
        };
        self.repository.save_milestone(&updated)?;
        Ok(updated)
    }

    /// Mark a milestone complete or incomplete.
    pub fn set_milestone_completed(
        &self,
        id: ProjectMilestoneId,
        completed: bool,
        now: DateTime<Utc>,
    ) -> Result<ProjectMilestone> {
        let existing = self
            .repository
            .milestone(id)?
            .ok_or_else(|| PccError::not_found("That milestone no longer exists."))?;
        let updated = ProjectMilestone {
            completed_at: completed.then_some(now),
            updated_at: now,
            ..existing
        };
        self.repository.save_milestone(&updated)?;
        Ok(updated)
    }

    /// Delete a milestone.
    pub fn delete_milestone(&self, id: ProjectMilestoneId) -> Result<()> {
        self.repository.delete_milestone(id)
    }

    /// Link a task to a project, replacing its existing project link.
    pub fn set_task_project(
        &self,
        task_id: TaskId,
        project_id: Option<ProjectId>,
        now: DateTime<Utc>,
    ) -> Result<()> {
        self.repository.set_task_project(task_id, project_id, now)
    }

    /// Projects linked to a task.
    pub fn projects_for_task(&self, task_id: TaskId) -> Result<Vec<Project>> {
        self.repository.projects_for_task(task_id)
    }

    /// Task identifiers linked to a project.
    pub fn linked_tasks(&self, project_id: ProjectId) -> Result<Vec<TaskId>> {
        self.repository.linked_tasks(project_id)
    }

    /// Sessions for a project.
    pub fn sessions(&self, project_id: ProjectId) -> Result<Vec<ProjectSession>> {
        self.repository.sessions(project_id)
    }

    /// Current active timer, if any.
    pub fn active_session(&self) -> Result<Option<ProjectSession>> {
        self.repository.active_session()
    }

    /// Start a timer, refusing to replace another running timer.
    pub fn start_session(
        &self,
        project_id: ProjectId,
        note: &str,
        now: DateTime<Utc>,
    ) -> Result<ProjectSession> {
        let project = self.require_project(project_id)?;
        if matches!(
            project.status,
            ProjectStatus::Completed | ProjectStatus::Archived
        ) {
            return Err(PccError::validation(
                "Reopen the project before starting a work timer.",
            ));
        }
        if let Some(active) = self.repository.active_session()? {
            return Err(PccError::validation(format!(
                "A timer is already running. Stop it first ({}).",
                active.id
            )));
        }
        let session = ProjectSession {
            id: ProjectSessionId::new(),
            project_id,
            started_at: now,
            ended_at: None,
            note: normalize_session_note(note)?,
        };
        self.repository.clear_paused_timer()?;
        self.repository.save_session(&session)?;
        Ok(session)
    }

    /// Current paused timer, if any.
    pub fn paused_timer(&self) -> Result<Option<PausedProjectTimer>> {
        self.repository.paused_timer()
    }

    /// Pause the running timer and remember the project/note.
    pub fn pause_session(
        &self,
        session_id: ProjectSessionId,
        now: DateTime<Utc>,
    ) -> Result<ProjectSession> {
        let stopped = self.stop_session(session_id, now)?;
        let paused = PausedProjectTimer {
            project_id: stopped.project_id,
            paused_at: now,
            note: stopped.note.clone(),
        };
        self.repository.save_paused_timer(&paused)?;
        Ok(stopped)
    }

    /// Resume the paused timer as a new segment.
    pub fn resume_paused_timer(&self, now: DateTime<Utc>) -> Result<ProjectSession> {
        let paused = self
            .repository
            .paused_timer()?
            .ok_or_else(|| PccError::not_found("There is no paused project timer."))?;
        self.start_session(paused.project_id, &paused.note, now)
    }

    /// Discard the paused timer without starting a session.
    pub fn discard_paused_timer(&self) -> Result<()> {
        self.repository.clear_paused_timer()
    }

    /// Stop a running timer.
    pub fn stop_session(
        &self,
        session_id: ProjectSessionId,
        now: DateTime<Utc>,
    ) -> Result<ProjectSession> {
        let existing = self
            .repository
            .active_session()?
            .filter(|session| session.id == session_id)
            .ok_or_else(|| PccError::not_found("That running timer no longer exists."))?;
        if now < existing.started_at {
            return Err(PccError::validation(
                "The timer cannot end before it started.",
            ));
        }
        let stopped = ProjectSession {
            ended_at: Some(now),
            ..existing
        };
        self.repository.save_session(&stopped)?;
        Ok(stopped)
    }

    /// Record a completed session manually.
    pub fn log_session(
        &self,
        project_id: ProjectId,
        started_at: DateTime<Utc>,
        ended_at: DateTime<Utc>,
        note: &str,
    ) -> Result<ProjectSession> {
        self.require_project(project_id)?;
        if ended_at < started_at {
            return Err(PccError::validation(
                "A session cannot end before it starts.",
            ));
        }
        let session = ProjectSession {
            id: ProjectSessionId::new(),
            project_id,
            started_at,
            ended_at: Some(ended_at),
            note: normalize_session_note(note)?,
        };
        self.repository.save_session(&session)?;
        Ok(session)
    }

    /// Correct a completed session's start/end/note.
    pub fn update_session(
        &self,
        project_id: ProjectId,
        session_id: ProjectSessionId,
        started_at: DateTime<Utc>,
        ended_at: DateTime<Utc>,
        note: &str,
    ) -> Result<ProjectSession> {
        let existing = self
            .sessions(project_id)?
            .into_iter()
            .find(|session| session.id == session_id)
            .ok_or_else(|| PccError::not_found("That session no longer exists on this project."))?;
        if existing.is_active() {
            return Err(PccError::validation(
                "Stop the running timer before editing its time.",
            ));
        }
        if ended_at < started_at {
            return Err(PccError::validation(
                "A session cannot end before it starts.",
            ));
        }
        let updated = ProjectSession {
            id: session_id,
            project_id,
            started_at,
            ended_at: Some(ended_at),
            note: normalize_session_note(note)?,
        };
        self.repository.save_session(&updated)?;
        Ok(updated)
    }

    /// Delete a session.
    pub fn delete_session(&self, id: ProjectSessionId) -> Result<()> {
        self.repository.delete_session(id)
    }

    fn require_project(&self, id: ProjectId) -> Result<Project> {
        self.repository
            .project(id)?
            .ok_or_else(|| PccError::not_found("That project no longer exists."))
    }
}

fn status_order(status: ProjectStatus) -> u8 {
    match status {
        ProjectStatus::Active => 0,
        ProjectStatus::Paused => 1,
        ProjectStatus::Completed => 2,
        ProjectStatus::Archived => 3,
    }
}

fn build_wrapup(
    project: &Project,
    sessions: &[ProjectSession],
    tasks_total: u32,
    tasks_completed: u32,
    now: DateTime<Utc>,
) -> ProjectWrapUp {
    let mut total_seconds = 0_i64;
    let mut session_count = 0_u32;
    let mut first_session_at: Option<DateTime<Utc>> = None;
    let mut last_session_at: Option<DateTime<Utc>> = None;
    let mut longest_session_seconds = 0_i64;
    let mut active_days: HashSet<NaiveDate> = HashSet::new();
    for session in sessions {
        let Some(duration) = session.duration() else {
            continue;
        };
        let seconds = duration.num_seconds().max(0);
        total_seconds += seconds;
        session_count += 1;
        longest_session_seconds = longest_session_seconds.max(seconds);
        first_session_at = Some(
            first_session_at
                .map(|first| first.min(session.started_at))
                .unwrap_or(session.started_at),
        );
        let ended = session.ended_at.unwrap_or(session.started_at);
        last_session_at = Some(last_session_at.map(|last| last.max(ended)).unwrap_or(ended));
        active_days.insert(session.started_at.with_timezone(&Local).date_naive());
    }
    let completed_at = project.completed_at.unwrap_or(now);
    ProjectWrapUp {
        project_id: project.id,
        project_name: project.name.clone(),
        start_date: project.start_date,
        target_date: project.target_date,
        completed_at,
        created_at: now,
        updated_at: now,
        total_seconds,
        session_count,
        active_days: u32::try_from(active_days.len()).unwrap_or(u32::MAX),
        first_session_at,
        last_session_at,
        longest_session_seconds,
        milestones_total: u32::try_from(project.milestones.len()).unwrap_or(u32::MAX),
        milestones_completed: u32::try_from(project.completed_milestones()).unwrap_or(u32::MAX),
        tasks_total,
        tasks_completed,
        note: String::new(),
    }
}

fn completed_at_for_status(
    existing: Option<DateTime<Utc>>,
    status: ProjectStatus,
    now: DateTime<Utc>,
) -> Option<DateTime<Utc>> {
    match status {
        ProjectStatus::Completed => existing.or(Some(now)),
        ProjectStatus::Archived => existing,
        ProjectStatus::Active | ProjectStatus::Paused => None,
    }
}

fn normalize_project_draft(mut draft: ProjectDraft) -> Result<ProjectDraft> {
    draft.name = draft.name.trim().to_owned();
    draft.description = draft.description.trim().to_owned();
    draft.repo_path = draft.repo_path.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    if draft.name.is_empty() {
        return Err(PccError::validation("A project needs a name."));
    }
    if draft.name.chars().count() > MAX_PROJECT_NAME_CHARS {
        return Err(PccError::validation(format!(
            "Project names must be {MAX_PROJECT_NAME_CHARS} characters or fewer."
        )));
    }
    if draft.description.chars().count() > MAX_PROJECT_DESCRIPTION_CHARS {
        return Err(PccError::validation(format!(
            "Project descriptions must be {MAX_PROJECT_DESCRIPTION_CHARS} characters or fewer."
        )));
    }
    if draft.notes.chars().count() > MAX_PROJECT_NOTES_CHARS {
        return Err(PccError::validation(format!(
            "Project notes must be {MAX_PROJECT_NOTES_CHARS} characters or fewer."
        )));
    }
    if draft.repo_path.chars().count() > MAX_PROJECT_REPO_PATH_CHARS {
        return Err(PccError::validation(format!(
            "Repository paths must be {MAX_PROJECT_REPO_PATH_CHARS} characters or fewer."
        )));
    }
    if let (Some(start), Some(target)) = (draft.start_date, draft.target_date)
        && target < start
    {
        return Err(PccError::validation(
            "The project target date cannot be before its start date.",
        ));
    }
    Ok(draft)
}

fn normalize_milestone_draft(mut draft: ProjectMilestoneDraft) -> Result<ProjectMilestoneDraft> {
    draft.title = draft.title.trim().to_owned();
    draft.notes = draft.notes.trim().to_owned();
    if draft.title.is_empty() {
        return Err(PccError::validation("A milestone needs a title."));
    }
    if draft.title.chars().count() > 200 {
        return Err(PccError::validation(
            "Milestone titles must be 200 characters or fewer.",
        ));
    }
    if draft.notes.chars().count() > 20_000 {
        return Err(PccError::validation(
            "Milestone notes must be 20000 characters or fewer.",
        ));
    }
    Ok(draft)
}

fn normalize_session_note(note: &str) -> Result<String> {
    let note = note.trim().to_owned();
    if note.chars().count() > MAX_SESSION_NOTE_CHARS {
        return Err(PccError::validation(format!(
            "Session notes must be {MAX_SESSION_NOTE_CHARS} characters or fewer."
        )));
    }
    Ok(note)
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    #[test]
    fn milestone_drafts_are_validated() {
        let empty = ProjectMilestoneDraft::default();
        assert!(normalize_milestone_draft(empty).is_err());
        let valid = normalize_milestone_draft(ProjectMilestoneDraft {
            title: " Ship ".to_owned(),
            notes: " Notes ".to_owned(),
            due_date: None,
        })
        .expect("valid");
        assert_eq!(valid.title, "Ship");
        assert_eq!(valid.notes, "Notes");
    }

    #[test]
    fn completion_time_tracks_status_changes() {
        let now = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
        assert_eq!(
            completed_at_for_status(None, ProjectStatus::Completed, now),
            Some(now)
        );
        assert_eq!(
            completed_at_for_status(Some(now), ProjectStatus::Archived, now),
            Some(now)
        );
        assert_eq!(
            completed_at_for_status(Some(now), ProjectStatus::Active, now),
            None
        );
    }
}
