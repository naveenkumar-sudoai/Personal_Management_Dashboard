//! Journal entry actions for the AI layer.

use chrono::{DateTime, NaiveDate, Utc};
use pcc_life::{
    GoalId, JournalEntry, JournalEntryDraft, JournalEntryId, JournalFilter, JournalLinkTarget,
    ProjectId,
};
use pcc_tasks::TaskId;
use serde_json::{Value, json};

use super::{AppAction, AppOp, ReadQuery, apply_string, ensure_allowed, error_text, required_id};
use crate::state::Workspace;

const JOURNAL_FIELDS: &[&str] = &["entry_date", "title", "body", "tags", "links"];

/// A validated journal operation.
#[derive(Clone, Debug)]
pub(crate) enum JournalOp {
    Save(JournalEntryDraft),
    Delete { id: JournalEntryId },
}

/// Read full journal entries, including bodies for editing.
pub(crate) fn read(
    resource: &str,
    workspace: &Workspace,
    _today: NaiveDate,
    query: &ReadQuery,
) -> Result<Vec<Value>, String> {
    let values = match resource {
        "journal_entries" => workspace
            .journal
            .entries(&JournalFilter {
                search: query.query.clone(),
                from: query.from,
                to: query.to,
            })
            .map_err(error_text)?
            .iter()
            .map(to_value)
            .collect::<Result<Vec<_>, _>>()?,
        _ => {
            return Err(format!(
                "Unknown journal resource '{resource}'. Call app_catalog."
            ));
        }
    };
    Ok(values)
}

/// Plan one journal operation.
pub(crate) fn plan(
    kind: &str,
    arguments: &Value,
    workspace: &Workspace,
    _today: NaiveDate,
) -> Result<Option<AppOp>, String> {
    let op = match kind {
        "journal.save" => plan_save(arguments, workspace)?,
        "journal.delete" => plan_delete(arguments, workspace)?,
        _ => return Ok(None),
    };
    Ok(Some(op))
}

/// Execute an approved journal operation.
pub(crate) fn execute(
    operation: JournalOp,
    workspace: &Workspace,
    now: DateTime<Utc>,
    _today: NaiveDate,
) -> Result<Value, String> {
    match operation {
        JournalOp::Save(draft) => {
            let entry = workspace
                .journal
                .save_entry(draft, now)
                .map_err(error_text)?;
            Ok(json!({
                "status": "saved",
                "id": entry.id.to_string(),
                "entry_date": entry.entry_date.to_string(),
                "title": entry.title,
            }))
        }
        JournalOp::Delete { id } => {
            workspace.journal.delete_entry(id).map_err(error_text)?;
            Ok(json!({"status": "deleted", "id": id.to_string()}))
        }
    }
}

/// Operation metadata for app_catalog.
pub(crate) fn catalog() -> Value {
    json!({
        "resources": [],
        "operations": [
            {"type":"journal.save","access":"confirmation","fields":"entry_date (required YYYY-MM-DD), title, body (Markdown), tags (array), links (array of {type: task|goal|project, id})","description":"Create or update the one journal entry for a date. Omitted fields are preserved for an existing date; a new date starts empty. The entry body is replaced if supplied."},
            {"type":"journal.delete","access":"destructive","fields":"id (required)","description":"Delete a journal entry."}
        ]
    })
}

fn plan_save(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, JOURNAL_FIELDS)?;
    let entry_date = super::optional_date(arguments, "entry_date")?
        .ok_or_else(|| "The field 'entry_date' is required.".to_owned())?;
    let existing = workspace
        .journal
        .entry_for_date(entry_date)
        .map_err(error_text)?;
    let mut draft = match &existing {
        Some(entry) => journal_draft_from(entry),
        None => JournalEntryDraft::new(entry_date),
    };
    let fields = apply_journal_fields(arguments, &mut draft, workspace)?;
    let preview = match existing {
        Some(entry) => format!(
            "Update journal entry for {} ({}){}",
            entry_date,
            if entry.title.trim().is_empty() {
                "untitled"
            } else {
                entry.title.as_str()
            },
            field_summary(&fields)
        ),
        None => format!("Create journal entry for {entry_date}"),
    };
    Ok(AppOp {
        action: AppAction::Journal(JournalOp::Save(draft)),
        preview,
        destructive: false,
    })
}

fn plan_delete(arguments: &Value, workspace: &Workspace) -> Result<AppOp, String> {
    ensure_allowed(arguments, &[])?;
    let id = required_id(arguments, "id")?;
    let entry = workspace
        .journal
        .entry(id)
        .map_err(error_text)?
        .ok_or_else(|| "That journal entry no longer exists.".to_owned())?;
    Ok(AppOp {
        action: AppAction::Journal(JournalOp::Delete { id }),
        preview: format!(
            "Delete journal entry for {} ({}). This cannot be undone.",
            entry.entry_date,
            if entry.title.trim().is_empty() {
                "untitled"
            } else {
                entry.title.as_str()
            }
        ),
        destructive: true,
    })
}

fn apply_journal_fields(
    arguments: &Value,
    draft: &mut JournalEntryDraft,
    workspace: &Workspace,
) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    if arguments.get("entry_date").is_some() {
        draft.entry_date = super::optional_date(arguments, "entry_date")?
            .ok_or_else(|| "The field 'entry_date' must be a local date.".to_owned())?;
        fields.push("entry_date".to_owned());
    }
    if apply_string(arguments, "title", &mut draft.title)? {
        fields.push("title".to_owned());
    }
    if apply_string(arguments, "body", &mut draft.body)? {
        fields.push("body".to_owned());
    }
    if let Some(value) = arguments.get("tags") {
        draft.tags = parse_tags(value)?;
        fields.push("tags".to_owned());
    }
    if let Some(value) = arguments.get("links") {
        draft.links = parse_links(value, workspace)?;
        fields.push("links".to_owned());
    }
    Ok(fields)
}

fn parse_tags(value: &Value) -> Result<Vec<String>, String> {
    let values = value
        .as_array()
        .ok_or_else(|| "The field 'tags' must be an array of strings.".to_owned())?;
    values
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "The field 'tags' must contain only strings.".to_owned())
        })
        .collect()
}

fn parse_links(value: &Value, workspace: &Workspace) -> Result<Vec<JournalLinkTarget>, String> {
    let values = value
        .as_array()
        .ok_or_else(|| "The field 'links' must be an array.".to_owned())?;
    let mut links = Vec::with_capacity(values.len());
    for value in values {
        let (kind, id) = link_parts(value)?;
        let link = match kind.as_str() {
            "task" => {
                let id: TaskId = id
                    .parse()
                    .map_err(|_| "A journal task link id is invalid.".to_owned())?;
                if workspace.tasks.task(id).map_err(error_text)?.is_none() {
                    return Err(
                        "A journal task link refers to a task that no longer exists.".to_owned(),
                    );
                }
                JournalLinkTarget::Task(id)
            }
            "goal" => {
                let id: GoalId = id
                    .parse()
                    .map_err(|_| "A journal goal link id is invalid.".to_owned())?;
                if workspace.goals.goal(id).map_err(error_text)?.is_none() {
                    return Err(
                        "A journal goal link refers to a goal that no longer exists.".to_owned(),
                    );
                }
                JournalLinkTarget::Goal(id)
            }
            "project" => {
                let id: ProjectId = id
                    .parse()
                    .map_err(|_| "A journal project link id is invalid.".to_owned())?;
                if workspace
                    .projects
                    .project(id)
                    .map_err(error_text)?
                    .is_none()
                {
                    return Err(
                        "A journal project link refers to a project that no longer exists."
                            .to_owned(),
                    );
                }
                JournalLinkTarget::Project(id)
            }
            _ => return Err("Journal link type must be task, goal or project.".to_owned()),
        };
        links.push(link);
    }
    Ok(links)
}

fn link_parts(value: &Value) -> Result<(String, String), String> {
    if let Some(object) = value.as_object() {
        if let Some(kind) = object.get("type").and_then(Value::as_str) {
            let id = object
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| "A journal link needs an id.".to_owned())?;
            return Ok((kind.to_ascii_lowercase(), id.to_owned()));
        }
        for (kind, item) in [
            ("task", object.get("Task")),
            ("goal", object.get("Goal")),
            ("project", object.get("Project")),
        ] {
            if let Some(Value::String(id)) = item {
                return Ok((kind.to_owned(), id.clone()));
            }
        }
    }
    Err("A journal link must be {type: task|goal|project, id} or a serialized link.".to_owned())
}

fn journal_draft_from(entry: &JournalEntry) -> JournalEntryDraft {
    JournalEntryDraft {
        entry_date: entry.entry_date,
        title: entry.title.clone(),
        body: entry.body.clone(),
        tags: entry.tags.clone(),
        links: entry.links.clone(),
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
