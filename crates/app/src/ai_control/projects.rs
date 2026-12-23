//! Project, milestone, timer and session actions for the AI layer.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_life::{
    Project, ProjectDraft, ProjectFilter, ProjectId, ProjectMilestone, ProjectMilestoneDraft,
    ProjectMilestoneId, ProjectSession, ProjectSessionId, ProjectStatus,
};
use pcc_tasks::TaskId;
use serde_json::{Value, json};

use super::{
    AppAction, AppOp, ReadQuery, apply_optional_date, apply_string, ensure_allowed, error_text,
    required_id, required_text,
};
use crate::state::Workspace;

const PROJECT_FIELDS: &[&str] = &[
    "name",
    "description",
    "status",
    "start_date",
    "target_date",
    "repo_path",
    "notes",
];
const MILESTONE_FIELDS: &[&str] = &["title", "notes", "due_date"];

/// A validated project operation.
#[derive(Clone, Debug)]
pub(crate) enum ProjectOp {
    Create(ProjectDraft),
    Update {
        id: ProjectId,
        draft: ProjectDraft,
    },
    Delete {
        id: ProjectId,
    },
    SetStatus {
        id: ProjectId,
        status: ProjectStatus,
    },
    MilestoneCreate {
        project_id: ProjectId,
        draft: ProjectMilestoneDraft,
    },
    MilestoneUpdate {
        id: ProjectMilestoneId,
        draft: ProjectMilestoneDraft,
    },
    MilestoneSetCompleted {
        id: ProjectMilestoneId,
        completed: bool,
    },
    MilestoneDelete {
        id: ProjectMilestoneId,
    },
    TimerStart {
        project_id: ProjectId,
        note: String,
    },
    TimerStop {
        session_id: ProjectSessionId,
    },
    TimerPause {
        session_id: ProjectSessionId,
    },
    TimerResume,
    TimerDiscard,
    SessionLog {
        project_id: ProjectId,
        started_at: DateTime<Utc>,
        ended_at: DateTime<Utc>,
        note: String,
    },
    SessionUpdate {
        project_id: ProjectId,
        session_id: ProjectSessionId,
        started_at: DateTime<Utc>,
        ended_at: DateTime<Utc>,
        note: String,
    },
    SessionDelete {
        id: ProjectSessionId,
    },
    LinkTask {
        project_id: ProjectId,
        task_id: TaskId,
    },
    UnlinkTask {
        task_id: TaskId,
    },
    WrapupNote {
        project_id: ProjectId,
        note: String,
    },
}

/// Read project resources.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    _today: NaiveDate,
    _query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let projects = || {
        workspace
            .projects
            .projects(&ProjectFilter::default())
            .map_err(error_text)
    };
    let values = match resource {
        "projects" => projects()?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        "project_sessions" => {
            let mut sessions = Vec::new();
            for project in projects()? {
                for session in workspace
                    .projects
                    .sessions(project.id)
                    .map_err(error_text)?
                {
                    sessions.push(to_value(&session)?);
                }
            }
            sessions
        }
        "project_timer" => {
            let mut values = Vec::new();
            if let Some(session) = workspace.projects.active_session().map_err(error_text)? {
                values.push(json!({"kind": "running", "session": session}));
            }
            if let Some(paused) = workspace.projects.paused_timer().map_err(error_text)? {
                values.push(json!({"kind": "paused", "timer": paused}));
            }
            values
        }
        "project_links" => {
            let mut links = Vec::new();
            for project in projects()? {
                let task_ids = workspace
                    .projects
                    .linked_tasks(project.id)
                    .map_err(error_text)?;
                links.push(json!({
                    "project_id": project.id.to_string(),
                    "project_name": project.name,
                    "task_ids": task_ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
                }));
            }
            links
        }
        "project_wrapups" => {
            let mut wrapups = Vec::new();
            for project in projects()? {
                if let Some(wrapup) = workspace.projects.wrapup(project.id).map_err(error_text)? {
                    wrapups.push(to_value(&wrapup)?);
                }
            }
            wrapups
        }
        _ => {
            return Err(format!(
                "Unknown project resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one project operation.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "projects.create" => {
            ensure_allowed(arguments, PROJECT_FIELDS)?;
            let name = required_text(arguments, "name")?;
            let mut draft = ProjectDraft::new();
            draft.name = name.clone();
            apply_project_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::Create(draft)),
                preview: format!("Create project '{name}'"),
                destructive: false,
            }
        }
        "projects.update" => {
            ensure_allowed(arguments, PROJECT_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let project = loader(workspace, id)?;
            let mut draft = project_draft_from(&project);
            let fields = apply_project_fields(arguments, &mut draft)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::Update { id, draft }),
                preview: format!(
                    "Update project '{}'{}",
                    project.name,
                    field_summary(&fields)
                ),
                destructive: false,
            }
        }
        "projects.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let project = loader(workspace, id)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::Delete { id }),
                preview: format!(
                    "Delete project '{}', its milestones, sessions and task links. This cannot be undone.",
                    project.name
                ),
                destructive: true,
            }
        }
        "projects.set_status" => {
            ensure_allowed(arguments, &["id", "status"])?;
            let id = required_id(arguments, "id")?;
            let project = loader(workspace, id)?;
            let status = parse_status(arguments)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::SetStatus { id, status }),
                preview: format!(
                    "Set project '{}' status to {}",
                    project.name,
                    status.label()
                ),
                destructive: false,
            }
        }
        "projects.wrapup.note" => {
            ensure_allowed(arguments, &["project_id", "note"])?;
            let project_id = required_id(arguments, "project_id")?;
            let project = loader(workspace, project_id)?;
            let note = arguments
                .get("note")
                .and_then(Value::as_str)
                .ok_or("The field 'note' is required.")?
                .to_owned();
            AppOp {
                action: AppAction::Projects(ProjectOp::WrapupNote { project_id, note }),
                preview: format!("Update the wrap-up note for '{}'", project.name),
                destructive: false,
            }
        }
        "projects.milestone.create" => {
            ensure_allowed(arguments, &["project_id", "title", "notes", "due_date"])?;
            let project_id = required_id(arguments, "project_id")?;
            let project = loader(workspace, project_id)?;
            let title = required_text(arguments, "title")?;
            let mut draft = ProjectMilestoneDraft {
                title: title.clone(),
                notes: String::new(),
                due_date: None,
            };
            apply_string(arguments, "notes", &mut draft.notes)?;
            apply_optional_date(arguments, "due_date", &mut draft.due_date)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::MilestoneCreate { project_id, draft }),
                preview: format!("Add milestone '{title}' to project '{}'", project.name),
                destructive: false,
            }
        }
        "projects.milestone.update" => {
            ensure_allowed(arguments, MILESTONE_FIELDS)?;
            let id = required_id(arguments, "id")?;
            let found = find_milestone(workspace, id)?;
            let mut draft = ProjectMilestoneDraft {
                title: found.title.clone(),
                notes: found.notes.clone(),
                due_date: found.due_date,
            };
            let mut fields = Vec::new();
            if apply_string(arguments, "title", &mut draft.title)? {
                fields.push("title".to_owned());
            }
            if apply_string(arguments, "notes", &mut draft.notes)? {
                fields.push("notes".to_owned());
            }
            if apply_optional_date(arguments, "due_date", &mut draft.due_date)? {
                fields.push("due_date".to_owned());
            }
            AppOp {
                action: AppAction::Projects(ProjectOp::MilestoneUpdate { id, draft }),
                preview: format!(
                    "Update project milestone '{}'{}",
                    found.title,
                    field_summary(&fields)
                ),
                destructive: false,
            }
        }
        "projects.milestone.set_completed" => {
            ensure_allowed(arguments, &["id", "completed"])?;
            let id = required_id(arguments, "id")?;
            let milestone = find_milestone(workspace, id)?;
            let completed = arguments
                .get("completed")
                .and_then(Value::as_bool)
                .ok_or_else(|| {
                    "The field 'completed' is required and must be true or false.".to_owned()
                })?;
            AppOp {
                action: AppAction::Projects(ProjectOp::MilestoneSetCompleted { id, completed }),
                preview: if completed {
                    format!("Mark project milestone '{}' complete", milestone.title)
                } else {
                    format!("Reopen project milestone '{}'", milestone.title)
                },
                destructive: false,
            }
        }
        "projects.milestone.delete" => {
            ensure_allowed(arguments, &[])?;
            let id = required_id(arguments, "id")?;
            let milestone = find_milestone(workspace, id)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::MilestoneDelete { id }),
                preview: format!(
                    "Delete project milestone '{}'. This cannot be undone.",
                    milestone.title
                ),
                destructive: true,
            }
        }
        "projects.timer.start" => {
            ensure_allowed(arguments, &["project_id", "note"])?;
            let project_id = required_id(arguments, "project_id")?;
            let project = loader(workspace, project_id)?;
            let note = super::optional_text(arguments, "note").unwrap_or_default();
            AppOp {
                action: AppAction::Projects(ProjectOp::TimerStart { project_id, note }),
                preview: format!("Start the project timer for '{}'", project.name),
                destructive: false,
            }
        }
        "projects.timer.stop" => {
            ensure_allowed(arguments, &["session_id"])?;
            let session_id = required_id(arguments, "session_id")?;
            let active = workspace
                .projects
                .active_session()
                .map_err(error_text)?
                .filter(|session| session.id == session_id)
                .ok_or_else(|| "That running timer no longer exists.".to_owned())?;
            let project = loader(workspace, active.project_id)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::TimerStop { session_id }),
                preview: format!("Stop the running timer for '{}'", project.name),
                destructive: false,
            }
        }
        "projects.timer.pause" => {
            ensure_allowed(arguments, &["session_id"])?;
            let session_id = required_id(arguments, "session_id")?;
            let active = workspace
                .projects
                .active_session()
                .map_err(error_text)?
                .filter(|session| session.id == session_id)
                .ok_or_else(|| "That running timer no longer exists.".to_owned())?;
            let project = loader(workspace, active.project_id)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::TimerPause { session_id }),
                preview: format!("Pause the running timer for '{}'", project.name),
                destructive: false,
            }
        }
        "projects.timer.resume" => {
            ensure_allowed(arguments, &[])?;
            if workspace
                .projects
                .paused_timer()
                .map_err(error_text)?
                .is_none()
            {
                return Err("There is no paused project timer.".to_owned());
            }
            AppOp {
                action: AppAction::Projects(ProjectOp::TimerResume),
                preview: "Resume the paused project timer".to_owned(),
                destructive: false,
            }
        }
        "projects.timer.discard" => {
            ensure_allowed(arguments, &[])?;
            if workspace
                .projects
                .paused_timer()
                .map_err(error_text)?
                .is_none()
            {
                return Err("There is no paused project timer.".to_owned());
            }
            AppOp {
                action: AppAction::Projects(ProjectOp::TimerDiscard),
                preview: "Discard the paused project timer. This cannot be undone.".to_owned(),
                destructive: true,
            }
        }
        "projects.session.log" => {
            ensure_allowed(arguments, &["project_id", "started_at", "ended_at", "note"])?;
            let project_id = required_id(arguments, "project_id")?;
            let project = loader(workspace, project_id)?;
            let started_at = required_datetime(arguments, "started_at")?;
            let ended_at = required_datetime(arguments, "ended_at")?;
            let note = super::optional_text(arguments, "note").unwrap_or_default();
            AppOp {
                action: AppAction::Projects(ProjectOp::SessionLog {
                    project_id,
                    started_at,
                    ended_at,
                    note,
                }),
                preview: format!("Log a completed session for project '{}'", project.name),
                destructive: false,
            }
        }
        "projects.session.update" => {
            ensure_allowed(
                arguments,
                &["project_id", "session_id", "started_at", "ended_at", "note"],
            )?;
            let project_id = required_id(arguments, "project_id")?;
            let session_id = required_id(arguments, "session_id")?;
            let project = loader(workspace, project_id)?;
            let existing = workspace
                .projects
                .sessions(project_id)
                .map_err(error_text)?
                .into_iter()
                .find(|session| session.id == session_id)
                .ok_or_else(|| "That session no longer exists on this project.".to_owned())?;
            let started_at =
                super::optional_datetime(arguments, "started_at")?.unwrap_or(existing.started_at);
            let ended_at = super::optional_datetime(arguments, "ended_at")?
                .or(existing.ended_at)
                .ok_or_else(|| "A completed session needs an ended_at timestamp.".to_owned())?;
            let note = super::optional_text(arguments, "note").unwrap_or(existing.note);
            AppOp {
                action: AppAction::Projects(ProjectOp::SessionUpdate {
                    project_id,
                    session_id,
                    started_at,
                    ended_at,
                    note,
                }),
                preview: format!("Update a completed session for project '{}'", project.name),
                destructive: false,
            }
        }
        "projects.session.delete" => {
            ensure_allowed(arguments, &[])?;
            let session_id = required_id(arguments, "id")?;
            let (project, session) = find_session(workspace, session_id)?;
            AppOp {
                action: AppAction::Projects(ProjectOp::SessionDelete { id: session_id }),
                preview: format!(
                    "Delete the session for '{}' starting {}. This cannot be undone.",
                    project.name, session.started_at
                ),
                destructive: true,
            }
        }
        "projects.task.link" => {
            ensure_allowed(arguments, &["project_id", "task_id"])?;
            let project_id = required_id(arguments, "project_id")?;
            let task_id = required_id(arguments, "task_id")?;
            let project = loader(workspace, project_id)?;
            let task = workspace
                .tasks
                .task(task_id)
                .map_err(error_text)?
                .ok_or_else(|| "That task no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Projects(ProjectOp::LinkTask {
                    project_id,
                    task_id,
                }),
                preview: format!(
                    "Link task '{}' to project '{}' (this replaces any other project link on that task)",
                    task.title, project.name
                ),
                destructive: false,
            }
        }
        "projects.task.unlink" => {
            ensure_allowed(arguments, &["task_id"])?;
            let task_id = required_id(arguments, "task_id")?;
            let task = workspace
                .tasks
                .task(task_id)
                .map_err(error_text)?
                .ok_or_else(|| "That task no longer exists.".to_owned())?;
            AppOp {
                action: AppAction::Projects(ProjectOp::UnlinkTask { task_id }),
                preview: format!(
                    "Remove the project link from task '{}'. This cannot be undone.",
                    task.title
                ),
                destructive: true,
            }
        }
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved project operation.
pub(crate) fn execute(
    operation: ProjectOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        ProjectOp::Create(draft) => {
            let project = workspace
                .projects
                .create_project(draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "created", "id": project.id.to_string(), "name": project.name}))
        }
        ProjectOp::Update { id, draft } => {
            let project = workspace
                .projects
                .update_project(id, draft, now)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": project.id.to_string(), "name": project.name}))
        }
        ProjectOp::Delete { id } => {
            workspace.projects.delete_project(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        ProjectOp::SetStatus { id, status } => {
            let project = workspace
                .projects
                .set_status(id, status, now)
                .map_err(error_text)?;
            let wrapup = workspace.projects.wrapup(project.id).map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "id": project.id.to_string(),
                "project_status": project.status.as_str(),
                "wrapup_captured": wrapup.is_some(),
            }))
        }
        ProjectOp::WrapupNote { project_id, note } => {
            let wrapup = workspace
                .projects
                .set_wrapup_note(project_id, &note, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "updated",
                "project_id": wrapup.project_id.to_string(),
                "note": wrapup.note,
            }))
        }
        ProjectOp::MilestoneCreate { project_id, draft } => {
            let milestone = workspace
                .projects
                .add_milestone(project_id, draft, now)
                .map_err(error_text)?;
            Ok(
                json!({"status": "created", "id": milestone.id.to_string(), "title": milestone.title}),
            )
        }
        ProjectOp::MilestoneUpdate { id, draft } => {
            let milestone = workspace
                .projects
                .update_milestone(id, draft, now)
                .map_err(error_text)?;
            Ok(
                json!({"status": "updated", "id": milestone.id.to_string(), "title": milestone.title}),
            )
        }
        ProjectOp::MilestoneSetCompleted { id, completed } => {
            let milestone = workspace
                .projects
                .set_milestone_completed(id, completed, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": if completed { "completed" } else { "reopened" },
                "id": milestone.id.to_string(),
                "title": milestone.title,
            }))
        }
        ProjectOp::MilestoneDelete { id } => {
            workspace
                .projects
                .delete_milestone(id)
                .map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        ProjectOp::TimerStart { project_id, note } => {
            let session = workspace
                .projects
                .start_session(project_id, &note, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "started",
                "session_id": session.id.to_string(),
                "project_id": session.project_id.to_string(),
            }))
        }
        ProjectOp::TimerStop { session_id } => {
            let session = workspace
                .projects
                .stop_session(session_id, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "stopped",
                "session_id": session.id.to_string(),
                "ended_at": session.ended_at.map(|value| value.to_rfc3339()),
            }))
        }
        ProjectOp::TimerPause { session_id } => {
            let session = workspace
                .projects
                .pause_session(session_id, now)
                .map_err(error_text)?;
            Ok(json!({"status": "paused", "session_id": session.id.to_string()}))
        }
        ProjectOp::TimerResume => {
            let session = workspace
                .projects
                .resume_paused_timer(now)
                .map_err(error_text)?;
            Ok(json!({"status": "resumed", "session_id": session.id.to_string()}))
        }
        ProjectOp::TimerDiscard => {
            workspace
                .projects
                .discard_paused_timer()
                .map_err(error_text)?;
            Ok(json!({"status": "discarded"}))
        }
        ProjectOp::SessionLog {
            project_id,
            started_at,
            ended_at,
            note,
        } => {
            let session = workspace
                .projects
                .log_session(project_id, started_at, ended_at, &note)
                .map_err(error_text)?;
            Ok(json!({"status": "logged", "id": session.id.to_string()}))
        }
        ProjectOp::SessionUpdate {
            project_id,
            session_id,
            started_at,
            ended_at,
            note,
        } => {
            let session = workspace
                .projects
                .update_session(project_id, session_id, started_at, ended_at, &note)
                .map_err(error_text)?;
            Ok(json!({"status": "updated", "id": session.id.to_string()}))
        }
        ProjectOp::SessionDelete { id } => {
            workspace.projects.delete_session(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
        ProjectOp::LinkTask {
            project_id,
            task_id,
        } => {
            workspace
                .projects
                .set_task_project(task_id, Some(project_id), now)
                .map_err(error_text)?;
            Ok(
                json!({"status": "linked", "project_id": project_id.to_string(), "task_id": task_id.to_string()}),
            )
        }
        ProjectOp::UnlinkTask { task_id } => {
            workspace
                .projects
                .set_task_project(task_id, None, now)
                .map_err(error_text)?;
            Ok(json!({"status": "unlinked", "task_id": task_id.to_string()}))
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"projects.create","access":"confirmation","fields":"name (required), description, status (active/paused/completed/archived), start_date, target_date, repo_path, notes","description":"Create a project."},
            {"type":"projects.update","access":"confirmation","fields":"id (required) plus any project field","description":"Update supplied project fields; milestones are preserved. Status transitions are applied."},
            {"type":"projects.delete","access":"destructive","fields":"id (required)","description":"Delete a project, its milestones, sessions and task links."},
            {"type":"projects.set_status","access":"confirmation","fields":"id (required), status (active/paused/completed/archived)","description":"Change project lifecycle status. Completing stops its running timer, clears its paused timer and freezes a wrap-up snapshot."},
            {"type":"projects.wrapup.note","access":"confirmation","fields":"project_id (required), note (required)","description":"Update the closing note on a project's completed wrap-up."},
            {"type":"projects.milestone.create","access":"confirmation","fields":"project_id (required), title (required), notes, due_date","description":"Add a project milestone."},
            {"type":"projects.milestone.update","access":"confirmation","fields":"id (required), title, notes, due_date","description":"Update a project milestone."},
            {"type":"projects.milestone.set_completed","access":"confirmation","fields":"id (required), completed (required boolean)","description":"Complete or reopen a project milestone."},
            {"type":"projects.milestone.delete","access":"destructive","fields":"id (required)","description":"Delete a project milestone."},
            {"type":"projects.timer.start","access":"confirmation","fields":"project_id (required), note","description":"Start the one global project timer. Clears any paused timer."},
            {"type":"projects.timer.stop","access":"confirmation","fields":"session_id (required)","description":"Stop the currently running timer."},
            {"type":"projects.timer.pause","access":"confirmation","fields":"session_id (required)","description":"Pause the currently running timer."},
            {"type":"projects.timer.resume","access":"confirmation","fields":null,"description":"Resume the paused timer."},
            {"type":"projects.timer.discard","access":"destructive","fields":null,"description":"Discard the paused timer state."},
            {"type":"projects.session.log","access":"confirmation","fields":"project_id (required), started_at (RFC3339 UTC), ended_at (RFC3339 UTC), note","description":"Log a completed work session directly."},
            {"type":"projects.session.update","access":"confirmation","fields":"project_id (required), session_id (required), started_at, ended_at, note","description":"Correct a completed session."},
            {"type":"projects.session.delete","access":"destructive","fields":"id (required)","description":"Delete a completed project session."},
            {"type":"projects.task.link","access":"confirmation","fields":"project_id (required), task_id (required)","description":"Set the task's project link; replaces any other project link."},
            {"type":"projects.task.unlink","access":"destructive","fields":"task_id (required)","description":"Remove the task's project link."}
        ]
    })
}

fn loader(workspace: &Workspace, id: ProjectId) -> Result<Project, String> {
    workspace
        .projects
        .project(id)
        .map_err(error_text)?
        .ok_or_else(|| "That project no longer exists.".to_owned())
}

fn find_milestone(
    workspace: &Workspace,
    id: ProjectMilestoneId,
) -> Result<ProjectMilestone, String> {
    for project in workspace
        .projects
        .projects(&ProjectFilter::default())
        .map_err(error_text)?
    {
        if let Some(milestone) = project.milestones.into_iter().find(|item| item.id == id) {
            return Ok(milestone);
        }
    }
    Err("That project milestone no longer exists.".to_owned())
}

fn find_session(
    workspace: &Workspace,
    id: ProjectSessionId,
) -> Result<(Project, ProjectSession), String> {
    for project in workspace
        .projects
        .projects(&ProjectFilter::default())
        .map_err(error_text)?
    {
        for session in workspace
            .projects
            .sessions(project.id)
            .map_err(error_text)?
        {
            if session.id == id {
                return Ok((project, session));
            }
        }
    }
    Err("That project session no longer exists.".to_owned())
}

fn apply_project_fields(
    arguments: &Value,
    draft: &mut ProjectDraft,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if apply_string(arguments, "name", &mut draft.name)? {
        fields.push("name".to_owned());
    }
    if apply_string(arguments, "description", &mut draft.description)? {
        fields.push("description".to_owned());
    }
    if arguments.get("status").is_some() {
        draft.status = parse_status(arguments)?;
        fields.push("status".to_owned());
    }
    if apply_optional_date(arguments, "start_date", &mut draft.start_date)? {
        fields.push("start_date".to_owned());
    }
    if apply_optional_date(arguments, "target_date", &mut draft.target_date)? {
        fields.push("target_date".to_owned());
    }
    if apply_string(arguments, "repo_path", &mut draft.repo_path)? {
        fields.push("repo_path".to_owned());
    }
    if apply_string(arguments, "notes", &mut draft.notes)? {
        fields.push("notes".to_owned());
    }
    Ok(fields)
}

fn parse_status(arguments: &Value) -> Result<ProjectStatus, String> {
    let text = required_text(arguments, "status")?;
    ProjectStatus::from_storage(&text)
        .ok_or_else(|| "Status must be active, paused, completed or archived.".to_owned())
}

fn required_datetime(arguments: &Value, name: &str) -> Result<DateTime<Utc>, String> {
    super::optional_datetime(arguments, name)?
        .ok_or_else(|| format!("The field '{name}' is required and must be an RFC3339 timestamp."))
}

fn project_draft_from(project: &Project) -> ProjectDraft {
    ProjectDraft {
        name: project.name.clone(),
        description: project.description.clone(),
        status: project.status,
        start_date: project.start_date,
        target_date: project.target_date,
        repo_path: project.repo_path.clone(),
        notes: project.notes.clone(),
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
