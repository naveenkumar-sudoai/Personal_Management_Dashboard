//! Goal and milestone actions for the AI layer.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_life::{
    Goal, GoalDraft, GoalFilter, GoalHorizon, GoalId, GoalStatus, GoalStatusFilter, MilestoneDraft,
    MilestoneId,
};
use pcc_tasks::TaskId;
use serde_json::{Value, json};

use super::{
    AppAction, AppOp, ReadQuery, apply_optional_date, apply_string, ensure_allowed, error_text,
    required_id, required_text,
};
use crate::state::Workspace;

const GOAL_FIELDS: &[&str] = &["title", "description", "horizon", "target_date"];
const MILESTONE_FIELDS: &[&str] = &["title", "due_date"];

/// A validated goal operation.
#[derive(Clone, Debug)]
pub(crate) enum GoalOp {
    Create(GoalDraft),
    Update {
        id: GoalId,
        draft: GoalDraft,
    },
    Delete {
        id: GoalId,
    },
    SetStatus {
        id: GoalId,
        status: GoalStatus,
    },
    MilestoneCreate {
        goal_id: GoalId,
        draft: MilestoneDraft,
    },
    MilestoneUpdate {
        id: MilestoneId,
        draft: MilestoneDraft,
    },
    MilestoneSetCompleted {
        id: MilestoneId,
        completed: bool,
    },
    MilestoneDelete {
        id: MilestoneId,
    },
    LinkTask {
        goal_id: GoalId,
        task_id: TaskId,
    },
    UnlinkTask {
        goal_id: GoalId,
        task_id: TaskId,
    },
}

/// Read goal resources.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    _today: NaiveDate,
    _query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "goals" => workspace
            .goals
            .goals(&GoalFilter {
                status: GoalStatusFilter::All,
                ..GoalFilter::default()
            })
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "goal_progress" => {
            let goals = workspace
                .goals
                .goals(&GoalFilter {
                    status: GoalStatusFilter::All,
                    ..GoalFilter::default()
                })
                .map_err(error_text)?;
            let mut values = Vec::with_capacity(goals.len());
            for goal in goals {
                let progress = workspace.goals.progress(goal.id).map_err(error_text)?;
                values.push(json!({
                    "id": goal.id.to_string(),
                    "title": goal.title,
                    "status": goal.status.as_str(),
                    "percent": progress.percent(),
                    "milestone_completed": progress.milestone_completed,
                    "milestone_total": progress.milestone_total,
                    "task_completed": progress.task_completed,
                    "task_total": progress.task_total,
                }));
            }
            values
        }
        _ => {
            return Err(format!(
                "Unknown goal resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one goal operation.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "goals.create" => plan_goal_create(arguments)?,
        "goals.update" => plan_goal_update(arguments, workspace)?,
        "goals.delete" => plan_goal_delete(arguments, workspace)?,
        "goals.set_status" => plan_goal_status(arguments, workspace)?,
        "goals.milestone.create" => plan_milestone_create(arguments, workspace)?,
        "goals.milestone.update" => plan_milestone_update(arguments, workspace)?,
        "goals.milestone.set_completed" => plan_milestone_complete(arguments, workspace)?,
        "goals.milestone.delete" => plan_milestone_delete(arguments, workspace)?,
        "goals.link_task" => plan_link_task(arguments, workspace, true)?,
        "goals.unlink_task" => plan_link_task(arguments, workspace, false)?,
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved goal operation.
pub(crate) fn execute(
    operation: GoalOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        GoalOp::Create(draft) => {
            let goal = workspace
                .goals
                .create_goal(draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": goal.id.to_string(), "title": goal.title}))
        }
        GoalOp::Update { id, draft } => {
            let goal = workspace
                .goals
                .update_goal(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": goal.id.to_string(), "title": goal.title}))
        }
        GoalOp::Delete { id } => {
            workspace.goals.delete_goal(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        GoalOp::SetStatus { id, status } => {
            let goal = workspace
                .goals
                .set_status(id, status, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "id": goal.id.to_string(),
                "goal_status": goal.status.as_str(),
            }))
        }
        GoalOp::MilestoneCreate { goal_id, draft } => {
            let milestone = workspace
                .goals
                .add_milestone(goal_id, draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "created",
                "id": milestone.id.to_string(),
                "goal_id": milestone.goal_id.to_string(),
                "title": milestone.title,
            }))
        }
        GoalOp::MilestoneUpdate { id, draft } => {
            let milestone = workspace
                .goals
                .update_milestone(id, draft, now)
                .map_err(error_text)?;
            Ok(
                json!({"status": "updated", "id": milestone.id.to_string(), "title": milestone.title}),
            )
        }
        GoalOp::MilestoneSetCompleted { id, completed } => {
            let milestone = workspace
                .goals
                .set_milestone_completed(id, completed, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": if completed { "completed" } else { "reopened" },
                "id": milestone.id.to_string(),
                "title": milestone.title,
            }))
        }
        GoalOp::MilestoneDelete { id } => {
            workspace.goals.delete_milestone(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        GoalOp::LinkTask { goal_id, task_id } => {
            workspace
                .goals
                .link_task(goal_id, task_id, now)
                .map_err(error_text)?;
            Ok(
                json!({"status": "linked", "goal_id": goal_id.to_string(), "task_id": task_id.to_string()}),
            )
        }
        GoalOp::UnlinkTask { goal_id, task_id } => {
            workspace
                .goals
                .unlink_task(goal_id, task_id)
                .map_err(error_text)?;
            Ok(
                json!({"status": "unlinked", "goal_id": goal_id.to_string(), "task_id": task_id.to_string()}),
            )
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"goals.create","access":"confirmation","fields":"title (required), description, horizon (short/long), target_date (YYYY-MM-DD)","description":"Create an active goal."},
            {"type":"goals.update","access":"confirmation","fields":"id (required), title, description, horizon, target_date","description":"Update goal fields; status and milestones are preserved."},
            {"type":"goals.delete","access":"destructive","fields":"id (required)","description":"Delete a goal, its milestones and task links. Tasks are kept."},
            {"type":"goals.set_status","access":"confirmation","fields":"id (required), status (active/completed/archived)","description":"Change goal lifecycle status."},
            {"type":"goals.milestone.create","access":"confirmation","fields":"goal_id (required), title (required), due_date (YYYY-MM-DD)","description":"Add a milestone to a goal."},
            {"type":"goals.milestone.update","access":"confirmation","fields":"id (required), title, due_date","description":"Update milestone fields."},
            {"type":"goals.milestone.set_completed","access":"confirmation","fields":"id (required), completed (required boolean)","description":"Complete or reopen a milestone."},
            {"type":"goals.milestone.delete","access":"destructive","fields":"id (required)","description":"Delete a milestone."},
            {"type":"goals.link_task","access":"confirmation","fields":"goal_id (required), task_id (required)","description":"Link an existing task to a goal."},
            {"type":"goals.unlink_task","access":"destructive","fields":"goal_id (required), task_id (required)","description":"Remove a task link from a goal."}
        ]
    })
}

fn plan_goal_create(arguments: &Value) -> Result<AppOp, String> {
    ensure_allowed(arguments, GOAL_FIELDS)?;
    let title = required_text(arguments, "title")?;
    let mut draft = GoalDraft::new();
    draft.title = title.clone();
    apply_goal_fields(arguments, &mut draft)?;
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::Create(draft)),
        preview: format!("Create goal '{title}'"),
        destructive: false,
    })
}

fn plan_goal_update(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, GOAL_FIELDS)?;
    let id = required_id(arguments, "id")?;
    let existing = workspace
        .goals
        .goal(id)
        .map_err(error_text)?
        .ok_or_else(|| "That goal no longer exists.".to_owned())?;
    let mut draft = goal_draft_from(&existing);
    let fields = apply_goal_fields(arguments, &mut draft)?;
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::Update { id, draft }),
        preview: format!("Update goal '{}'{}", existing.title, field_summary(&fields)),
        destructive: false,
    })
}

fn plan_goal_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = required_id(arguments, "id")?;
    let goal = workspace
        .goals
        .goal(id)
        .map_err(error_text)?
        .ok_or_else(|| "That goal no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::Delete { id }),
        preview: format!(
            "Delete goal '{}', its milestones and task links. Tasks are kept. This cannot be undone.",
            goal.title
        ),
        destructive: true,
    })
}

fn plan_goal_status(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["id", "status"])?;
    let id = required_id(arguments, "id")?;
    let goal = workspace
        .goals
        .goal(id)
        .map_err(error_text)?
        .ok_or_else(|| "That goal no longer exists.".to_owned())?;
    let text = required_text(arguments, "status")?;
    let status = GoalStatus::from_storage(&text)
        .ok_or_else(|| "Status must be active, completed or archived.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::SetStatus { id, status }),
        preview: format!("Set goal '{}' status to {}", goal.title, status.label()),
        destructive: false,
    })
}

fn plan_milestone_create(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["goal_id", "title", "due_date"])?;
    let goal_id = required_id(arguments, "goal_id")?;
    let goal = workspace
        .goals
        .goal(goal_id)
        .map_err(error_text)?
        .ok_or_else(|| "That goal no longer exists.".to_owned())?;
    let title = required_text(arguments, "title")?;
    let mut draft = MilestoneDraft {
        title: title.clone(),
        due_date: None,
    };
    apply_optional_date(arguments, "due_date", &mut draft.due_date)?;
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::MilestoneCreate { goal_id, draft }),
        preview: format!("Add milestone '{title}' to goal '{}'", goal.title),
        destructive: false,
    })
}

fn plan_milestone_update(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, MILESTONE_FIELDS)?;
    let id = required_id(arguments, "id")?;
    let milestone = workspace
        .goals
        .milestone(id)
        .map_err(error_text)?
        .ok_or_else(|| "That milestone no longer exists.".to_owned())?;
    let mut draft = MilestoneDraft {
        title: milestone.title.clone(),
        due_date: milestone.due_date,
    };
    let mut fields = Vec::new();
    if apply_string(arguments, "title", &mut draft.title)? {
        fields.push("title".to_owned());
    }
    if apply_optional_date(arguments, "due_date", &mut draft.due_date)? {
        fields.push("due_date".to_owned());
    }
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::MilestoneUpdate { id, draft }),
        preview: format!(
            "Update milestone '{}'{}",
            milestone.title,
            field_summary(&fields)
        ),
        destructive: false,
    })
}

fn plan_milestone_complete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["id", "completed"])?;
    let id = required_id(arguments, "id")?;
    let milestone = workspace
        .goals
        .milestone(id)
        .map_err(error_text)?
        .ok_or_else(|| "That milestone no longer exists.".to_owned())?;
    let completed = arguments
        .get("completed")
        .and_then(Value::as_bool)
        .ok_or_else(|| "The field 'completed' is required and must be true or false.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::MilestoneSetCompleted { id, completed }),
        preview: if completed {
            format!("Mark milestone '{}' complete", milestone.title)
        } else {
            format!("Reopen milestone '{}'", milestone.title)
        },
        destructive: false,
    })
}

fn plan_milestone_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = required_id(arguments, "id")?;
    let milestone = workspace
        .goals
        .milestone(id)
        .map_err(error_text)?
        .ok_or_else(|| "That milestone no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Goals(GoalOp::MilestoneDelete { id }),
        preview: format!(
            "Delete milestone '{}'. This cannot be undone.",
            milestone.title
        ),
        destructive: true,
    })
}

fn plan_link_task(arguments: &Value, workspace: &Workspace, link: bool) -> Result<AppOp, String> {
    ensure_allowed(arguments, &["goal_id", "task_id"])?;
    let goal_id = required_id(arguments, "goal_id")?;
    let task_id = required_id(arguments, "task_id")?;
    let goal = workspace
        .goals
        .goal(goal_id)
        .map_err(error_text)?
        .ok_or_else(|| "That goal no longer exists.".to_owned())?;
    let task = workspace
        .tasks
        .task(task_id)
        .map_err(error_text)?
        .ok_or_else(|| "That task no longer exists.".to_owned())?;
    let operation = if link {
        GoalOp::LinkTask { goal_id, task_id }
    } else {
        GoalOp::UnlinkTask { goal_id, task_id }
    };
    Ok(AppOp {
        action: AppAction::Goals(operation),
        preview: if link {
            format!("Link task '{}' to goal '{}'", task.title, goal.title)
        } else {
            format!(
                "Unlink task '{}' from goal '{}'. This cannot be undone.",
                task.title, goal.title
            )
        },
        destructive: !link,
    })
}

fn apply_goal_fields(arguments: &Value, draft: &mut GoalDraft) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "title", &mut draft.title)? {
        fields.push("title".to_owned());
    }
    if apply_string(arguments, "description", &mut draft.description)? {
        fields.push("description".to_owned());
    }
    if let Some(value) = arguments.get("horizon") {
        let text = value
            .as_str()
            .ok_or_else(|| "The field 'horizon' must be a string.".to_owned())?;
        draft.horizon = GoalHorizon::from_storage(text)
            .ok_or_else(|| "Horizon must be short or long.".to_owned())?;
        fields.push("horizon".to_owned());
    }
    if apply_optional_date(arguments, "target_date", &mut draft.target_date)? {
        fields.push("target_date".to_owned());
    }
    Ok(fields)
}

fn goal_draft_from(goal: &Goal) -> GoalDraft {
    GoalDraft {
        title: goal.title.clone(),
        description: goal.description.clone(),
        horizon: goal.horizon,
        target_date: goal.target_date,
    }
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value)
        .map_err(|error| format!("Could not serialize local record: {error}"))
}

fn field_summary(fields: &[String]) -> String {
    if fields.is_empty() {
        String::new()
    } else {
        format!(" (fields: {})", fields.join(", "))
    }
}
