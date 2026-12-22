//! Goals, milestones and their links to tasks.
//!
//! Goals are independent records. A goal can be completed without completing
//! every linked task, and linked tasks may be completed without closing the
//! goal. Progress is reported from both milestones and linked tasks so the user
//! can see how day-to-day work contributes to the larger objective.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_tasks::TaskId;
use serde::{Deserialize, Serialize};

use crate::ids::{GoalId, MilestoneId};

/// Expected time horizon for a goal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalHorizon {
    /// A near-term goal.
    #[default]
    ShortTerm,
    /// A long-term goal.
    LongTerm,
}

impl GoalHorizon {
    /// Every horizon, in display order.
    pub const ALL: [Self; 2] = [Self::ShortTerm, Self::LongTerm];

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::ShortTerm => "Short-term",
            Self::LongTerm => "Long-term",
        }
    }

    /// Stable database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ShortTerm => "short",
            Self::LongTerm => "long",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "short" => Some(Self::ShortTerm),
            "long" => Some(Self::LongTerm),
            _ => None,
        }
    }
}

/// Lifecycle state of a goal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GoalStatus {
    /// Currently being pursued.
    #[default]
    Active,
    /// Completed by the user.
    Completed,
    /// Kept for reference, not actively shown.
    Archived,
}

impl GoalStatus {
    /// Every status, in display order.
    pub const ALL: [Self; 3] = [Self::Active, Self::Completed, Self::Archived];

    /// Human-readable label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Completed => "Completed",
            Self::Archived => "Archived",
        }
    }

    /// Stable database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Archived => "archived",
        }
    }

    /// Parse a database value.
    pub fn from_storage(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "completed" => Some(Self::Completed),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

/// A milestone belonging to a goal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Milestone {
    /// Identifier.
    pub id: MilestoneId,
    /// Owning goal.
    pub goal_id: GoalId,
    /// Milestone title.
    pub title: String,
    /// Optional target date.
    pub due_date: Option<NaiveDate>,
    /// Completion timestamp in UTC.
    pub completed_at: Option<DateTime<Utc>>,
    /// Display order within the goal.
    pub position: i64,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// User-entered milestone fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MilestoneDraft {
    /// Required title.
    pub title: String,
    /// Optional target date.
    pub due_date: Option<NaiveDate>,
}

/// A goal with its milestones loaded.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    /// Identifier.
    pub id: GoalId,
    /// Required title.
    pub title: String,
    /// Optional longer description.
    pub description: String,
    /// Short- or long-term horizon.
    pub horizon: GoalHorizon,
    /// Current lifecycle state.
    pub status: GoalStatus,
    /// Optional target date.
    pub target_date: Option<NaiveDate>,
    /// Completion timestamp in UTC, if completed.
    pub completed_at: Option<DateTime<Utc>>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
    /// Milestones in display order.
    pub milestones: Vec<Milestone>,
}

/// User-entered goal fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GoalDraft {
    /// Required title.
    pub title: String,
    /// Optional description.
    pub description: String,
    /// Time horizon.
    pub horizon: GoalHorizon,
    /// Optional target date.
    pub target_date: Option<NaiveDate>,
}

impl GoalDraft {
    /// Start an empty short-term goal draft.
    pub fn new() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            horizon: GoalHorizon::ShortTerm,
            target_date: None,
        }
    }
}

impl Default for GoalDraft {
    fn default() -> Self {
        Self::new()
    }
}

/// Status filter for the goal list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GoalStatusFilter {
    /// Active goals only.
    #[default]
    Active,
    /// Completed goals only.
    Completed,
    /// Archived goals only.
    Archived,
    /// Every status.
    All,
}

/// Filters for searching goals.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoalFilter {
    /// Status restriction.
    pub status: GoalStatusFilter,
    /// Optional horizon restriction.
    pub horizon: Option<GoalHorizon>,
    /// Case-insensitive title/description search.
    pub search: String,
}

/// Progress of a goal derived from milestones and linked tasks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GoalProgress {
    /// Number of milestones.
    pub milestone_total: u32,
    /// Number of completed milestones.
    pub milestone_completed: u32,
    /// Number of linked tasks.
    pub task_total: u32,
    /// Number of completed linked tasks.
    pub task_completed: u32,
}

impl GoalProgress {
    /// Weighted completion percentage across milestones and linked tasks.
    pub fn percent(self) -> u32 {
        let total = self.milestone_total + self.task_total;
        if total == 0 {
            0
        } else {
            let completed = self.milestone_completed + self.task_completed;
            ((completed as f32 / total as f32) * 100.0).round() as u32
        }
    }
}

/// Persistence operations for goals.
pub trait GoalRepository: Send + Sync {
    /// Goals matching a filter, newest or ordered by target date depending on the implementation.
    fn goals(&self, filter: &GoalFilter) -> Result<Vec<Goal>>;
    /// Look up one goal with milestones.
    fn goal(&self, id: GoalId) -> Result<Option<Goal>>;
    /// Insert or update goal fields. Milestones are saved separately.
    fn save_goal(&self, goal: &Goal) -> Result<()>;
    /// Delete a goal. Linked tasks remain and links are removed.
    fn delete_goal(&self, id: GoalId) -> Result<()>;
    /// Milestones for one goal in display order.
    fn milestones(&self, goal_id: GoalId) -> Result<Vec<Milestone>>;
    /// Look up one milestone.
    fn milestone(&self, id: MilestoneId) -> Result<Option<Milestone>>;
    /// Insert or update a milestone.
    fn save_milestone(&self, milestone: &Milestone) -> Result<()>;
    /// Delete a milestone.
    fn delete_milestone(&self, id: MilestoneId) -> Result<()>;
    /// Link a task to a goal idempotently.
    fn link_task(&self, goal_id: GoalId, task_id: TaskId, now: DateTime<Utc>) -> Result<()>;
    /// Remove a task link if present.
    fn unlink_task(&self, goal_id: GoalId, task_id: TaskId) -> Result<()>;
    /// Replace all of a task's goal links with zero or one goal atomically.
    fn set_task_goal(
        &self,
        task_id: TaskId,
        goal_id: Option<GoalId>,
        now: DateTime<Utc>,
    ) -> Result<()>;
    /// Goals linked to a task, with milestones loaded.
    fn goals_for_task(&self, task_id: TaskId) -> Result<Vec<Goal>>;
    /// Task identifiers linked to a goal.
    fn linked_tasks(&self, goal_id: GoalId) -> Result<Vec<TaskId>>;
    /// Progress counts for a goal.
    fn progress(&self, goal_id: GoalId) -> Result<GoalProgress>;
}

/// Goal validation and business operations over a repository.
#[derive(Clone, Debug)]
pub struct GoalService<R> {
    repository: R,
}

/// Maximum title/description lengths.
pub const MAX_GOAL_TITLE_CHARS: usize = 200;
/// Maximum goal description length.
pub const MAX_GOAL_DESCRIPTION_CHARS: usize = 20_000;
/// Maximum milestone title length.
pub const MAX_MILESTONE_TITLE_CHARS: usize = 200;
/// Maximum milestones per goal.
pub const MAX_MILESTONES_PER_GOAL: usize = 200;

impl<R: GoalRepository> GoalService<R> {
    /// Wrap a goal repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// List goals matching the filter.
    pub fn goals(&self, filter: &GoalFilter) -> Result<Vec<Goal>> {
        self.repository.goals(filter)
    }

    /// Look up one goal.
    pub fn goal(&self, id: GoalId) -> Result<Option<Goal>> {
        self.repository.goal(id)
    }

    /// Create a goal.
    pub fn create_goal(&self, draft: GoalDraft, now: DateTime<Utc>) -> Result<Goal> {
        let draft = normalize_goal_draft(draft)?;
        let goal = Goal {
            id: GoalId::new(),
            title: draft.title,
            description: draft.description,
            horizon: draft.horizon,
            status: GoalStatus::Active,
            target_date: draft.target_date,
            completed_at: None,
            created_at: now,
            updated_at: now,
            milestones: Vec::new(),
        };
        self.repository.save_goal(&goal)?;
        Ok(goal)
    }

    /// Update goal fields while preserving status and milestones.
    pub fn update_goal(&self, id: GoalId, draft: GoalDraft, now: DateTime<Utc>) -> Result<Goal> {
        let draft = normalize_goal_draft(draft)?;
        let existing = self
            .repository
            .goal(id)?
            .ok_or_else(|| PccError::not_found("That goal no longer exists."))?;
        let updated = Goal {
            title: draft.title,
            description: draft.description,
            horizon: draft.horizon,
            target_date: draft.target_date,
            updated_at: now,
            ..existing
        };
        self.repository.save_goal(&updated)?;
        Ok(updated)
    }

    /// Set a goal's lifecycle status. Completion time is recorded on transition.
    pub fn set_status(&self, id: GoalId, status: GoalStatus, now: DateTime<Utc>) -> Result<Goal> {
        let mut existing = self
            .repository
            .goal(id)?
            .ok_or_else(|| PccError::not_found("That goal no longer exists."))?;
        if existing.status != status {
            existing.status = status;
            existing.completed_at = match status {
                GoalStatus::Completed => existing.completed_at.or(Some(now)),
                GoalStatus::Active => None,
                GoalStatus::Archived => existing.completed_at,
            };
            existing.updated_at = now;
            self.repository.save_goal(&existing)?;
        }
        Ok(existing)
    }

    /// Delete a goal. Linked tasks are untouched.
    pub fn delete_goal(&self, id: GoalId) -> Result<()> {
        self.repository.delete_goal(id)
    }

    /// Look up one milestone.
    pub fn milestone(&self, id: MilestoneId) -> Result<Option<Milestone>> {
        self.repository.milestone(id)
    }

    /// Add a milestone at the end of the goal's milestone list.
    pub fn add_milestone(
        &self,
        goal_id: GoalId,
        draft: MilestoneDraft,
        now: DateTime<Utc>,
    ) -> Result<Milestone> {
        let title = normalize_milestone_title(&draft.title)?;
        let existing = self.repository.milestones(goal_id)?;
        if existing.len() >= MAX_MILESTONES_PER_GOAL {
            return Err(PccError::validation(format!(
                "A goal can have at most {MAX_MILESTONES_PER_GOAL} milestones."
            )));
        }
        if self.repository.goal(goal_id)?.is_none() {
            return Err(PccError::not_found("That goal no longer exists."));
        }
        let milestone = Milestone {
            id: MilestoneId::new(),
            goal_id,
            title,
            due_date: draft.due_date,
            completed_at: None,
            position: existing
                .last()
                .map(|milestone| milestone.position + 1)
                .unwrap_or(0),
            created_at: now,
            updated_at: now,
        };
        self.repository.save_milestone(&milestone)?;
        Ok(milestone)
    }

    /// Update milestone fields while preserving completion state.
    pub fn update_milestone(
        &self,
        id: MilestoneId,
        draft: MilestoneDraft,
        now: DateTime<Utc>,
    ) -> Result<Milestone> {
        let existing = self
            .repository
            .milestone(id)?
            .ok_or_else(|| PccError::not_found("That milestone no longer exists."))?;
        let title = normalize_milestone_title(&draft.title)?;
        let updated = Milestone {
            title,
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
        id: MilestoneId,
        completed: bool,
        now: DateTime<Utc>,
    ) -> Result<Milestone> {
        let mut existing = self
            .repository
            .milestone(id)?
            .ok_or_else(|| PccError::not_found("That milestone no longer exists."))?;
        if completed && existing.completed_at.is_none() {
            existing.completed_at = Some(now);
            existing.updated_at = now;
            self.repository.save_milestone(&existing)?;
        } else if !completed && existing.completed_at.is_some() {
            existing.completed_at = None;
            existing.updated_at = now;
            self.repository.save_milestone(&existing)?;
        }
        Ok(existing)
    }

    /// Delete a milestone.
    pub fn delete_milestone(&self, id: MilestoneId) -> Result<()> {
        self.repository.delete_milestone(id)
    }

    /// Link a task to a goal if not already linked.
    pub fn link_task(&self, goal_id: GoalId, task_id: TaskId, now: DateTime<Utc>) -> Result<()> {
        self.repository.link_task(goal_id, task_id, now)
    }

    /// Unlink a task from a goal.
    pub fn unlink_task(&self, goal_id: GoalId, task_id: TaskId) -> Result<()> {
        self.repository.unlink_task(goal_id, task_id)
    }

    /// Give a task a single primary goal, or clear its goal.
    pub fn set_task_goal(
        &self,
        task_id: TaskId,
        goal_id: Option<GoalId>,
        now: DateTime<Utc>,
    ) -> Result<()> {
        self.repository.set_task_goal(task_id, goal_id, now)
    }

    /// Goals associated with a task.
    pub fn goals_for_task(&self, task_id: TaskId) -> Result<Vec<Goal>> {
        self.repository.goals_for_task(task_id)
    }

    /// Tasks linked to a goal.
    pub fn linked_tasks(&self, goal_id: GoalId) -> Result<Vec<TaskId>> {
        self.repository.linked_tasks(goal_id)
    }

    /// Progress counts for a goal.
    pub fn progress(&self, goal_id: GoalId) -> Result<GoalProgress> {
        self.repository.progress(goal_id)
    }
}

fn normalize_goal_draft(mut draft: GoalDraft) -> Result<GoalDraft> {
    draft.title = draft.title.trim().to_owned();
    draft.description = draft.description.trim().to_owned();
    if draft.title.is_empty() {
        return Err(PccError::validation("A goal needs a title."));
    }
    if draft.title.chars().count() > MAX_GOAL_TITLE_CHARS {
        return Err(PccError::validation(format!(
            "Goal titles must be {MAX_GOAL_TITLE_CHARS} characters or fewer."
        )));
    }
    if draft.description.chars().count() > MAX_GOAL_DESCRIPTION_CHARS {
        return Err(PccError::validation(format!(
            "Goal descriptions must be {MAX_GOAL_DESCRIPTION_CHARS} characters or fewer."
        )));
    }
    Ok(draft)
}

fn normalize_milestone_title(title: &str) -> Result<String> {
    let title = title.trim().to_owned();
    if title.is_empty() {
        return Err(PccError::validation("A milestone needs a title."));
    }
    if title.chars().count() > MAX_MILESTONE_TITLE_CHARS {
        return Err(PccError::validation(format!(
            "Milestone titles must be {MAX_MILESTONE_TITLE_CHARS} characters or fewer."
        )));
    }
    Ok(title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_is_weighted_over_milestones_and_tasks() {
        let progress = GoalProgress {
            milestone_total: 2,
            milestone_completed: 1,
            task_total: 2,
            task_completed: 1,
        };
        assert_eq!(progress.percent(), 50);
        assert_eq!(GoalProgress::default().percent(), 0);
    }

    #[test]
    fn horizon_and_status_round_trip() {
        for value in GoalHorizon::ALL {
            assert_eq!(GoalHorizon::from_storage(value.as_str()), Some(value));
        }
        for value in GoalStatus::ALL {
            assert_eq!(GoalStatus::from_storage(value.as_str()), Some(value));
        }
        assert!(GoalHorizon::from_storage("unknown").is_none());
    }
}
