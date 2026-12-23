//! Task application service: validation, recurring-task rules and CRUD.
//!
//! All writes go through this service, which makes it a reusable boundary for
//! the desktop UI now and for future AI tools and mobile clients later.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};

use crate::dates::next_due_date;
use crate::ids::SavedTaskViewId;
use crate::ids::{SubtaskId, TaskCategoryId, TaskId, TaskListId};
use crate::models::{
    CompleteTaskOutcome, MAX_LIST_NAME_CHARS, MAX_SUBTASKS_PER_TASK, MAX_TAG_CHARS,
    MAX_TAGS_PER_TASK, MAX_TASK_NOTES_CHARS, MAX_TASK_TITLE_CHARS, Subtask, SubtaskDraft, Task,
    TaskCategory, TaskCounts, TaskDraft, TaskFilter, TaskList, TaskPriority, TaskRecurrence,
};
use crate::repository::TaskRepository;
use crate::saved_views::{SavedTaskView, SavedTaskViewDraft, SavedTaskViewKind};

/// Stateless task business logic over a repository.
#[derive(Clone, Debug)]
pub struct TaskService<R> {
    repository: R,
}

struct PreparedDraft {
    title: String,
    notes: String,
    list_id: TaskListId,
    category_id: Option<TaskCategoryId>,
    priority: TaskPriority,
    due_date: Option<NaiveDate>,
    recurrence: TaskRecurrence,
    tags: Vec<String>,
    subtasks: Vec<SubtaskDraft>,
}

impl<R: TaskRepository> TaskService<R> {
    /// Wrap a repository implementation.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// All task lists in creation order.
    pub fn lists(&self) -> Result<Vec<TaskList>> {
        self.repository.lists()
    }

    /// The default Inbox list. Its presence is a database invariant.
    pub fn default_list(&self) -> Result<TaskList> {
        self.repository
            .lists()?
            .into_iter()
            .find(|list| list.is_default)
            .ok_or_else(|| PccError::Database("The default Inbox task list is missing.".to_owned()))
    }

    /// Create a custom task list.
    pub fn create_list(&self, name: &str, color: &str, now: DateTime<Utc>) -> Result<TaskList> {
        let list = TaskList {
            id: TaskListId::new(),
            name: normalize_list_name(name)?,
            color: normalize_color(color)?,
            is_default: false,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_list(&list)?;
        Ok(list)
    }

    /// Rename or recolor a list. The default flag is never changed.
    pub fn update_list(
        &self,
        id: TaskListId,
        name: &str,
        color: &str,
        now: DateTime<Utc>,
    ) -> Result<TaskList> {
        let existing = self
            .repository
            .list(id)?
            .ok_or_else(|| PccError::not_found("That task list no longer exists."))?;
        let updated = TaskList {
            name: normalize_list_name(name)?,
            color: normalize_color(color)?,
            updated_at: now,
            ..existing
        };
        self.repository.save_list(&updated)?;
        Ok(updated)
    }

    /// Delete a custom list. The default list and non-empty lists are protected.
    pub fn delete_list(&self, id: TaskListId) -> Result<()> {
        let existing = self
            .repository
            .list(id)?
            .ok_or_else(|| PccError::not_found("That task list no longer exists."))?;
        if existing.is_default {
            return Err(PccError::conflict(
                "The default Inbox list cannot be deleted. Rename it instead if needed.",
            ));
        }
        self.repository.delete_list(id)
    }

    /// All task categories.
    pub fn categories(&self) -> Result<Vec<TaskCategory>> {
        self.repository.categories()
    }

    /// Create a custom category.
    pub fn create_category(&self, name: &str, now: DateTime<Utc>) -> Result<TaskCategory> {
        let category = TaskCategory {
            id: TaskCategoryId::new(),
            name: normalize_category_name(name)?,
            created_at: now,
        };
        self.repository.save_category(&category)?;
        Ok(category)
    }

    /// Rename a category.
    pub fn update_category(
        &self,
        id: TaskCategoryId,
        name: &str,
        _now: DateTime<Utc>,
    ) -> Result<TaskCategory> {
        let existing = self
            .repository
            .categories()?
            .into_iter()
            .find(|category| category.id == id)
            .ok_or_else(|| PccError::not_found("That category no longer exists."))?;
        let updated = TaskCategory {
            name: normalize_category_name(name)?,
            ..existing
        };
        self.repository.save_category(&updated)?;
        Ok(updated)
    }

    /// Delete a category. Tasks in it become uncategorised.
    pub fn delete_category(&self, id: TaskCategoryId) -> Result<()> {
        if !self
            .repository
            .categories()?
            .iter()
            .any(|category| category.id == id)
        {
            return Err(PccError::not_found("That category no longer exists."));
        }
        self.repository.delete_category(id)
    }

    /// Tags currently attached to at least one task.
    pub fn tags(&self) -> Result<Vec<String>> {
        self.repository.tags()
    }

    /// All shared tags, including journal-only tags.
    pub fn all_tags(&self) -> Result<Vec<String>> {
        self.repository.all_tags()
    }

    /// Rename a shared tag. An existing target tag is merged.
    pub fn rename_tag(&self, old: &str, new: &str) -> Result<()> {
        let old = normalize_single_tag(old)?;
        let new = normalize_single_tag(new)?;
        self.repository.rename_tag(&old, &new)
    }

    /// Delete a shared tag from tasks and journal entries.
    pub fn delete_tag(&self, name: &str) -> Result<()> {
        let name = normalize_single_tag(name)?;
        self.repository.delete_tag(&name)
    }

    /// List tasks using a query filter.
    pub fn tasks(&self, filter: &TaskFilter, reference_date: NaiveDate) -> Result<Vec<Task>> {
        let mut filter = filter.clone();
        filter.search = normalize_optional_search(filter.search);
        filter.tag = normalize_optional_tag(filter.tag);
        self.repository.tasks(&filter, reference_date)
    }

    /// Fetch one task aggregate.
    pub fn task(&self, id: TaskId) -> Result<Option<Task>> {
        self.repository.task(id)
    }

    /// Create a task after validating and normalising user input.
    pub fn create_task(&self, draft: TaskDraft, now: DateTime<Utc>) -> Result<Task> {
        let prepared = self.prepare_draft(draft)?;
        let id = TaskId::new();
        let task = Task {
            id,
            title: prepared.title,
            notes: prepared.notes,
            list_id: prepared.list_id,
            category_id: prepared.category_id,
            priority: prepared.priority,
            due_date: prepared.due_date,
            recurrence: prepared.recurrence,
            recurrence_source_id: None,
            completed_at: None,
            created_at: now,
            updated_at: now,
            tags: prepared.tags,
            subtasks: build_subtasks(id, &prepared.subtasks, &[], now),
        };
        self.repository.save_task(&task)?;
        Ok(task)
    }

    /// Update an existing task's editable fields.
    ///
    /// Completion state, creation time and recurrence provenance are preserved.
    pub fn update_task(&self, id: TaskId, draft: TaskDraft, now: DateTime<Utc>) -> Result<Task> {
        let existing = self
            .repository
            .task(id)?
            .ok_or_else(|| PccError::not_found("That task no longer exists."))?;
        let prepared = self.prepare_draft(draft)?;
        let task = Task {
            id,
            title: prepared.title,
            notes: prepared.notes,
            list_id: prepared.list_id,
            category_id: prepared.category_id,
            priority: prepared.priority,
            due_date: prepared.due_date,
            recurrence: prepared.recurrence,
            recurrence_source_id: existing.recurrence_source_id,
            completed_at: existing.completed_at,
            created_at: existing.created_at,
            updated_at: now,
            tags: prepared.tags,
            subtasks: build_subtasks(id, &prepared.subtasks, &existing.subtasks, now),
        };
        self.repository.save_task(&task)?;
        Ok(task)
    }

    /// Delete a task after verifying that it exists.
    pub fn delete_task(&self, id: TaskId) -> Result<()> {
        if self.repository.task(id)?.is_none() {
            return Err(PccError::not_found("That task no longer exists."));
        }
        self.repository.delete_task(id)
    }

    /// Complete or reopen a task.
    ///
    /// Completing a recurring task creates its next due instance once, in the
    /// same database transaction as the completion. Reopening does not delete a
    /// previously generated next instance.
    pub fn set_completed(
        &self,
        id: TaskId,
        completed: bool,
        now: DateTime<Utc>,
        today: NaiveDate,
    ) -> Result<CompleteTaskOutcome> {
        let mut task = self
            .repository
            .task(id)?
            .ok_or_else(|| PccError::not_found("That task no longer exists."))?;

        if completed {
            if task.completed_at.is_some() {
                let successor = if task.recurrence.is_recurring() {
                    self.repository.find_recurrence_successor(task.id)?
                } else {
                    None
                };
                return Ok(CompleteTaskOutcome {
                    task,
                    next_task: successor,
                });
            }

            task.completed_at = Some(now);
            task.updated_at = now;

            let mut next_task = None;
            if task.recurrence.is_recurring() {
                if let Some(existing_successor) =
                    self.repository.find_recurrence_successor(task.id)?
                {
                    next_task = Some(existing_successor);
                } else {
                    let due_date = task.due_date.ok_or_else(|| {
                        PccError::validation(
                            "A repeating task needs a due date before it can be completed.",
                        )
                    })?;
                    let next_due =
                        next_due_date(due_date, task.recurrence, today).ok_or_else(|| {
                            PccError::validation(
                                "The next occurrence falls outside the supported date range.",
                            )
                        })?;
                    let next_id = TaskId::new();
                    let subtasks = task
                        .subtasks
                        .iter()
                        .enumerate()
                        .map(|(index, subtask)| Subtask {
                            id: SubtaskId::new(),
                            task_id: next_id,
                            title: subtask.title.clone(),
                            completed: false,
                            position: index as i64,
                            created_at: now,
                            updated_at: now,
                        })
                        .collect();
                    next_task = Some(Task {
                        id: next_id,
                        title: task.title.clone(),
                        notes: task.notes.clone(),
                        list_id: task.list_id,
                        category_id: task.category_id,
                        priority: task.priority,
                        due_date: Some(next_due),
                        recurrence: task.recurrence,
                        recurrence_source_id: Some(task.id),
                        completed_at: None,
                        created_at: now,
                        updated_at: now,
                        tags: task.tags.clone(),
                        subtasks,
                    });
                }
            }

            self.repository.save_completion(&task, next_task.as_ref())?;
            Ok(CompleteTaskOutcome { task, next_task })
        } else {
            if task.completed_at.is_none() {
                return Ok(CompleteTaskOutcome {
                    task,
                    next_task: None,
                });
            }
            task.completed_at = None;
            task.updated_at = now;
            self.repository.save_task(&task)?;
            Ok(CompleteTaskOutcome {
                task,
                next_task: None,
            })
        }
    }

    /// Aggregate counters, in one repository call.
    pub fn counts(&self, reference_date: NaiveDate) -> Result<TaskCounts> {
        self.repository.counts(reference_date)
    }

    fn prepare_draft(&self, draft: TaskDraft) -> Result<PreparedDraft> {
        let title = draft.title.trim().to_owned();
        if title.is_empty() {
            return Err(PccError::validation("A task needs a title."));
        }
        if title.chars().count() > MAX_TASK_TITLE_CHARS {
            return Err(PccError::validation(format!(
                "Task titles must be {MAX_TASK_TITLE_CHARS} characters or fewer."
            )));
        }
        if draft.notes.chars().count() > MAX_TASK_NOTES_CHARS {
            return Err(PccError::validation(format!(
                "Task notes must be {MAX_TASK_NOTES_CHARS} characters or fewer."
            )));
        }
        if draft.recurrence.is_recurring() && draft.due_date.is_none() {
            return Err(PccError::validation(
                "Choose a due date before making a task repeat.",
            ));
        }

        if self.repository.list(draft.list_id)?.is_none() {
            return Err(PccError::validation(
                "Choose an existing task list before saving.",
            ));
        }
        if let Some(category_id) = draft.category_id
            && !self
                .repository
                .categories()?
                .iter()
                .any(|category| category.id == category_id)
        {
            return Err(PccError::validation(
                "That category no longer exists. Choose another or leave it uncategorised.",
            ));
        }

        let tags = normalize_tags(draft.tags)?;
        let subtasks = normalize_subtasks(draft.subtasks)?;

        Ok(PreparedDraft {
            title,
            notes: draft.notes,
            list_id: draft.list_id,
            category_id: draft.category_id,
            priority: draft.priority,
            due_date: draft.due_date,
            recurrence: draft.recurrence,
            tags,
            subtasks,
        })
    }

    /// All saved task views.
    pub fn saved_views(&self) -> Result<Vec<SavedTaskView>> {
        self.repository.saved_views()
    }

    /// Create a saved task view.
    pub fn create_saved_view(
        &self,
        draft: SavedTaskViewDraft,
        now: DateTime<Utc>,
    ) -> Result<SavedTaskView> {
        let draft = self.prepare_saved_view(draft)?;
        let view = SavedTaskView {
            id: SavedTaskViewId::new(),
            name: draft.name,
            kind: draft.kind,
            list_id: draft.list_id,
            search: draft.search,
            category_id: draft.category_id,
            priority: draft.priority,
            tag: draft.tag,
            created_at: now,
            updated_at: now,
        };
        self.repository.save_saved_view(&view)?;
        Ok(view)
    }

    /// Update a saved task view.
    pub fn update_saved_view(
        &self,
        id: SavedTaskViewId,
        draft: SavedTaskViewDraft,
        now: DateTime<Utc>,
    ) -> Result<SavedTaskView> {
        let draft = self.prepare_saved_view(draft)?;
        let existing = self
            .repository
            .saved_views()?
            .into_iter()
            .find(|view| view.id == id)
            .ok_or_else(|| PccError::not_found("That saved view no longer exists."))?;
        let view = SavedTaskView {
            name: draft.name,
            kind: draft.kind,
            list_id: draft.list_id,
            search: draft.search,
            category_id: draft.category_id,
            priority: draft.priority,
            tag: draft.tag,
            updated_at: now,
            ..existing
        };
        self.repository.save_saved_view(&view)?;
        Ok(view)
    }

    /// Delete a saved task view.
    pub fn delete_saved_view(&self, id: SavedTaskViewId) -> Result<()> {
        self.repository.delete_saved_view(id)
    }

    fn prepare_saved_view(&self, mut draft: SavedTaskViewDraft) -> Result<SavedTaskViewDraft> {
        draft.name = draft.name.trim().to_owned();
        if draft.name.is_empty() {
            return Err(PccError::validation("A saved view needs a name."));
        }
        if draft.name.chars().count() > 80 {
            return Err(PccError::validation(
                "Saved view names must be 80 characters or fewer.",
            ));
        }
        draft.search = draft.search.trim().to_owned();
        if draft.search.chars().count() > 200 {
            return Err(PccError::validation(
                "Saved view searches must be 200 characters or fewer.",
            ));
        }
        draft.tag = draft
            .tag
            .map(|tag| tag.trim().trim_start_matches('#').to_owned())
            .filter(|tag| !tag.is_empty());
        if let Some(tag) = &draft.tag
            && tag.chars().count() > MAX_TAG_CHARS
        {
            return Err(PccError::validation(format!(
                "Saved view tags must be {MAX_TAG_CHARS} characters or fewer."
            )));
        }
        if draft.kind == SavedTaskViewKind::List {
            let list_id = draft.list_id.ok_or_else(|| {
                PccError::validation("Choose a list for a list-based saved view.")
            })?;
            if !self
                .repository
                .lists()?
                .iter()
                .any(|list| list.id == list_id)
            {
                return Err(PccError::not_found("That task list no longer exists."));
            }
            draft.list_id = Some(list_id);
        } else {
            draft.list_id = None;
        }
        if let Some(category_id) = draft.category_id
            && !self
                .repository
                .categories()?
                .iter()
                .any(|category| category.id == category_id)
        {
            return Err(PccError::not_found("That task category no longer exists."));
        }
        Ok(draft)
    }
}

fn normalize_optional_search(search: Option<String>) -> Option<String> {
    search
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn normalize_optional_tag(tag: Option<String>) -> Option<String> {
    tag.map(|value| value.trim_start_matches('#').trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn normalize_list_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(PccError::validation("A task list needs a name."));
    }
    if name.chars().count() > MAX_LIST_NAME_CHARS {
        return Err(PccError::validation(format!(
            "List names must be {MAX_LIST_NAME_CHARS} characters or fewer."
        )));
    }
    Ok(name.to_owned())
}

fn normalize_category_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(PccError::validation("A category needs a name."));
    }
    if name.chars().count() > MAX_LIST_NAME_CHARS {
        return Err(PccError::validation(format!(
            "Category names must be {MAX_LIST_NAME_CHARS} characters or fewer."
        )));
    }
    Ok(name.to_owned())
}

fn normalize_color(color: &str) -> Result<String> {
    let color = color.trim();
    let valid = color.len() == 7
        && color.starts_with('#')
        && color[1..]
            .chars()
            .all(|character| character.is_ascii_hexdigit());
    if !valid {
        return Err(PccError::validation(
            "List colors must use the #RRGGBB format.",
        ));
    }
    Ok(color.to_ascii_uppercase())
}

fn normalize_tags(raw_tags: Vec<String>) -> Result<Vec<String>> {
    let mut tags = Vec::new();
    let mut seen = HashSet::new();

    for raw in raw_tags {
        let mut tag = raw.trim().trim_start_matches('#').trim();
        if tag.is_empty() {
            continue;
        }
        if tag.contains(',') || tag.contains('\n') || tag.contains('\r') {
            return Err(PccError::validation(
                "Tags cannot contain commas or line breaks.",
            ));
        }
        if tag.chars().count() > MAX_TAG_CHARS {
            return Err(PccError::validation(format!(
                "Tags must be {MAX_TAG_CHARS} characters or fewer."
            )));
        }
        tag = tag.trim_end_matches('#').trim();
        if tag.is_empty() {
            continue;
        }
        if seen.insert(tag.to_lowercase()) {
            tags.push(tag.to_owned());
        }
    }

    if tags.len() > MAX_TAGS_PER_TASK {
        return Err(PccError::validation(format!(
            "A task can have at most {MAX_TAGS_PER_TASK} tags."
        )));
    }
    tags.sort_by_key(|tag| tag.to_lowercase());
    Ok(tags)
}

fn normalize_single_tag(value: &str) -> Result<String> {
    normalize_tags(vec![value.to_owned()])?
        .into_iter()
        .next()
        .ok_or_else(|| PccError::validation("A tag needs a name."))
}

fn normalize_subtasks(raw_subtasks: Vec<SubtaskDraft>) -> Result<Vec<SubtaskDraft>> {
    if raw_subtasks.len() > MAX_SUBTASKS_PER_TASK {
        return Err(PccError::validation(format!(
            "A task can have at most {MAX_SUBTASKS_PER_TASK} subtasks."
        )));
    }

    let mut seen = HashSet::new();
    let mut subtasks = Vec::with_capacity(raw_subtasks.len());
    for raw in raw_subtasks {
        let title = raw.title.trim().to_owned();
        if title.is_empty() {
            return Err(PccError::validation(
                "Every subtask needs a title, or remove the empty subtask.",
            ));
        }
        if title.chars().count() > MAX_TASK_TITLE_CHARS {
            return Err(PccError::validation(format!(
                "Subtask titles must be {MAX_TASK_TITLE_CHARS} characters or fewer."
            )));
        }
        let id = raw.id.unwrap_or_else(SubtaskId::new);
        if !seen.insert(id) {
            return Err(PccError::validation(
                "A duplicated subtask was detected. Reopen the task and try again.",
            ));
        }
        subtasks.push(SubtaskDraft {
            id: Some(id),
            title,
            completed: raw.completed,
        });
    }
    Ok(subtasks)
}

fn build_subtasks(
    task_id: TaskId,
    drafts: &[SubtaskDraft],
    existing: &[Subtask],
    now: DateTime<Utc>,
) -> Vec<Subtask> {
    drafts
        .iter()
        .enumerate()
        .map(|(index, draft)| {
            let created_at = draft
                .id
                .and_then(|id| {
                    existing
                        .iter()
                        .find(|subtask| subtask.id == id)
                        .map(|subtask| subtask.created_at)
                })
                .unwrap_or(now);
            Subtask {
                id: draft.id.unwrap_or_else(SubtaskId::new),
                task_id,
                title: draft.title.clone(),
                completed: draft.completed,
                position: index as i64,
                created_at,
                updated_at: now,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_trimmed_deduplicated_and_hash_prefix_is_removed() {
        let tags = normalize_tags(vec![
            "  #Work ".to_owned(),
            "work".to_owned(),
            "".to_owned(),
            "deep-focus".to_owned(),
        ])
        .expect("tags are valid");
        assert_eq!(tags, vec!["deep-focus", "Work"]);
    }

    #[test]
    fn tags_reject_commas() {
        assert!(normalize_tags(vec!["one,two".to_owned()]).is_err());
    }

    #[test]
    fn duplicate_subtask_ids_are_rejected() {
        let id = SubtaskId::new();
        let result = normalize_subtasks(vec![
            SubtaskDraft {
                id: Some(id),
                title: "One".to_owned(),
                completed: false,
            },
            SubtaskDraft {
                id: Some(id),
                title: "Two".to_owned(),
                completed: false,
            },
        ]);
        assert!(result.is_err());
    }

    #[test]
    fn colors_must_be_hex_triplets() {
        assert_eq!(normalize_color("#2dd4bf").expect("valid color"), "#2DD4BF");
        assert!(normalize_color("teal").is_err());
        assert!(normalize_color("#12345").is_err());
    }
}
