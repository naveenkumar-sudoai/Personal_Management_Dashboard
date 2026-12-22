//! Daily Markdown journal entries with tags and cross-module links.

use std::collections::HashSet;

use chrono::{DateTime, NaiveDate, Utc};
use pcc_core::{PccError, Result};
use pcc_tasks::TaskId;
use serde::{Deserialize, Serialize};

use crate::ids::{GoalId, JournalEntryId, ProjectId};

/// Maximum journal title length.
pub const MAX_JOURNAL_TITLE_CHARS: usize = 200;
/// Maximum journal body length.
pub const MAX_JOURNAL_BODY_CHARS: usize = 500_000;
/// Maximum tags on an entry.
pub const MAX_JOURNAL_TAGS: usize = 30;
/// Maximum characters in a journal tag.
pub const MAX_JOURNAL_TAG_CHARS: usize = 40;
/// Maximum links on an entry.
pub const MAX_JOURNAL_LINKS: usize = 100;

/// A link target from a journal entry to another module.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JournalLinkTarget {
    /// A task.
    Task(TaskId),
    /// A goal.
    Goal(GoalId),
    /// A project.
    Project(ProjectId),
}

impl JournalLinkTarget {
    /// Stable database target type.
    pub fn target_type(&self) -> &'static str {
        match self {
            Self::Task(_) => "task",
            Self::Goal(_) => "goal",
            Self::Project(_) => "project",
        }
    }

    /// Identifier as a string.
    pub fn target_id(&self) -> String {
        match self {
            Self::Task(id) => id.to_string(),
            Self::Goal(id) => id.to_string(),
            Self::Project(id) => id.to_string(),
        }
    }

    /// Reconstruct from database columns.
    pub fn from_storage(kind: &str, id: &str) -> Result<Self> {
        match kind {
            "task" => id
                .parse()
                .map(Self::Task)
                .map_err(|error| PccError::Database(format!("Invalid journal task link: {error}"))),
            "goal" => id
                .parse()
                .map(Self::Goal)
                .map_err(|error| PccError::Database(format!("Invalid journal goal link: {error}"))),
            "project" => id.parse().map(Self::Project).map_err(|error| {
                PccError::Database(format!("Invalid journal project link: {error}"))
            }),
            _ => Err(PccError::Database(format!(
                "Unknown journal link target type: {kind}"
            ))),
        }
    }
}

/// A complete journal entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    /// Identifier.
    pub id: JournalEntryId,
    /// Local calendar date; at most one entry per date.
    pub entry_date: NaiveDate,
    /// Optional title.
    pub title: String,
    /// Markdown body.
    pub body: String,
    /// Tags, case-insensitively unique and sorted.
    pub tags: Vec<String>,
    /// Cross-module links.
    pub links: Vec<JournalLinkTarget>,
    /// Creation timestamp in UTC.
    pub created_at: DateTime<Utc>,
    /// Last update timestamp in UTC.
    pub updated_at: DateTime<Utc>,
}

/// User-entered journal fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JournalEntryDraft {
    /// Local calendar date.
    pub entry_date: NaiveDate,
    /// Optional title.
    pub title: String,
    /// Markdown body.
    pub body: String,
    /// Raw tags.
    pub tags: Vec<String>,
    /// Cross-module links.
    pub links: Vec<JournalLinkTarget>,
}

impl JournalEntryDraft {
    /// Start an empty draft for a date.
    pub fn new(entry_date: NaiveDate) -> Self {
        Self {
            entry_date,
            title: String::new(),
            body: String::new(),
            tags: Vec::new(),
            links: Vec::new(),
        }
    }
}

/// Journal list filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JournalFilter {
    /// Case-insensitive title/body/tag search.
    pub search: String,
    /// Earliest date, inclusive.
    pub from: Option<NaiveDate>,
    /// Latest date, inclusive.
    pub to: Option<NaiveDate>,
}

/// Persistence operations for journal entries.
pub trait JournalRepository: Send + Sync {
    /// All entries with tags and links.
    fn entries(&self) -> Result<Vec<JournalEntry>>;
    /// Look up one entry.
    fn entry(&self, id: JournalEntryId) -> Result<Option<JournalEntry>>;
    /// Look up one entry by date.
    fn entry_for_date(&self, date: NaiveDate) -> Result<Option<JournalEntry>>;
    /// Insert or update an entry, replacing tags and links atomically.
    fn save_entry(&self, entry: &JournalEntry) -> Result<()>;
    /// Delete an entry.
    fn delete_entry(&self, id: JournalEntryId) -> Result<()>;
}

/// Journal validation and daily-entry operations.
#[derive(Clone, Debug)]
pub struct JournalService<R> {
    repository: R,
}

impl<R: JournalRepository> JournalService<R> {
    /// Wrap a journal repository.
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Borrow the underlying repository.
    pub fn repository(&self) -> &R {
        &self.repository
    }

    /// Entries matching the filter, newest date first.
    pub fn entries(&self, filter: &JournalFilter) -> Result<Vec<JournalEntry>> {
        let search = filter.search.trim().to_lowercase();
        let mut entries = self.repository.entries()?;
        entries.retain(|entry| {
            let date_ok = filter.from.is_none_or(|from| entry.entry_date >= from)
                && filter.to.is_none_or(|to| entry.entry_date <= to);
            let search_ok = search.is_empty()
                || entry.title.to_lowercase().contains(&search)
                || entry.body.to_lowercase().contains(&search)
                || entry
                    .tags
                    .iter()
                    .any(|tag| tag.to_lowercase().contains(&search));
            date_ok && search_ok
        });
        entries.sort_by(|left, right| {
            right
                .entry_date
                .cmp(&left.entry_date)
                .then_with(|| right.updated_at.cmp(&left.updated_at))
        });
        Ok(entries)
    }

    /// Look up one entry by identifier.
    pub fn entry(&self, id: JournalEntryId) -> Result<Option<JournalEntry>> {
        self.repository.entry(id)
    }

    /// Look up one entry by date.
    pub fn entry_for_date(&self, date: NaiveDate) -> Result<Option<JournalEntry>> {
        self.repository.entry_for_date(date)
    }

    /// Create or update the single entry for a date.
    pub fn save_entry(&self, draft: JournalEntryDraft, now: DateTime<Utc>) -> Result<JournalEntry> {
        let draft = normalize_draft(draft)?;
        let existing = self.repository.entry_for_date(draft.entry_date)?;
        let (id, created_at) = existing
            .map(|entry| (entry.id, entry.created_at))
            .unwrap_or_else(|| (JournalEntryId::new(), now));
        let entry = JournalEntry {
            id,
            entry_date: draft.entry_date,
            title: draft.title,
            body: draft.body,
            tags: draft.tags,
            links: draft.links,
            created_at,
            updated_at: now,
        };
        self.repository.save_entry(&entry)?;
        self.repository
            .entry(entry.id)?
            .ok_or_else(|| PccError::Database("The saved journal entry disappeared.".to_owned()))
    }

    /// Delete an entry.
    pub fn delete_entry(&self, id: JournalEntryId) -> Result<()> {
        self.repository.delete_entry(id)
    }
}

/// Render one entry as a portable Markdown document.
pub fn render_markdown(entry: &JournalEntry) -> String {
    let mut output = String::new();
    if entry.title.trim().is_empty() {
        output.push_str(&format!("# {}\n", entry.entry_date));
    } else {
        output.push_str(&format!("# {}\n", entry.title));
        output.push_str(&format!("\n_{}_\n", entry.entry_date));
    }
    if !entry.tags.is_empty() {
        output.push('\n');
        for tag in &entry.tags {
            output.push_str(&format!("#{tag} "));
        }
        output.push('\n');
    }
    if !entry.links.is_empty() {
        output.push('\n');
        for link in &entry.links {
            output.push_str(&format!(
                "- linked {}: {}\n",
                link.target_type(),
                link.target_id()
            ));
        }
    }
    if !entry.body.trim().is_empty() {
        output.push('\n');
        output.push_str(entry.body.trim_end());
        output.push('\n');
    }
    output
}

fn normalize_draft(mut draft: JournalEntryDraft) -> Result<JournalEntryDraft> {
    draft.title = draft.title.trim().to_owned();
    draft.body = draft.body.trim_end().to_owned();
    if draft.title.chars().count() > MAX_JOURNAL_TITLE_CHARS {
        return Err(PccError::validation(format!(
            "Journal titles must be {MAX_JOURNAL_TITLE_CHARS} characters or fewer."
        )));
    }
    if draft.body.chars().count() > MAX_JOURNAL_BODY_CHARS {
        return Err(PccError::validation(format!(
            "Journal entries must be {MAX_JOURNAL_BODY_CHARS} characters or fewer."
        )));
    }

    let mut seen_tags = HashSet::new();
    let mut tags = Vec::new();
    for raw in draft.tags {
        let tag = raw.trim().trim_start_matches('#').trim().to_owned();
        if tag.is_empty() {
            continue;
        }
        if tag.chars().count() > MAX_JOURNAL_TAG_CHARS {
            return Err(PccError::validation(format!(
                "Journal tags must be {MAX_JOURNAL_TAG_CHARS} characters or fewer."
            )));
        }
        let key = tag.to_lowercase();
        if seen_tags.insert(key) {
            tags.push(tag);
        }
    }
    tags.sort_by_key(|tag| tag.to_lowercase());
    if tags.len() > MAX_JOURNAL_TAGS {
        return Err(PccError::validation(format!(
            "A journal entry can have at most {MAX_JOURNAL_TAGS} tags."
        )));
    }
    draft.tags = tags;

    let mut seen_links = HashSet::new();
    draft.links.retain(|link| seen_links.insert(link.clone()));
    if draft.links.len() > MAX_JOURNAL_LINKS {
        return Err(PccError::validation(format!(
            "A journal entry can have at most {MAX_JOURNAL_LINKS} links."
        )));
    }
    Ok(draft)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_contains_title_date_tags_and_body() {
        let entry = JournalEntry {
            id: JournalEntryId::new(),
            entry_date: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
            title: "A good day".to_owned(),
            body: "Wrote code.".to_owned(),
            tags: vec!["work".to_owned()],
            links: vec![JournalLinkTarget::Goal(GoalId::new())],
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let markdown = render_markdown(&entry);
        assert!(markdown.contains("# A good day"));
        assert!(markdown.contains("_2026-12-23_"));
        assert!(markdown.contains("#work"));
        assert!(markdown.contains("linked goal:"));
        assert!(markdown.contains("Wrote code."));
    }

    #[test]
    fn validation_normalizes_tags_and_deduplicates_links() {
        let goal = GoalId::new();
        let draft = normalize_draft(JournalEntryDraft {
            entry_date: NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
            title: " Title ".to_owned(),
            body: " Body \n".to_owned(),
            tags: vec![" #Work ".to_owned(), "work".to_owned(), "".to_owned()],
            links: vec![JournalLinkTarget::Goal(goal), JournalLinkTarget::Goal(goal)],
        })
        .expect("normalize");
        assert_eq!(draft.title, "Title");
        assert_eq!(draft.body, " Body");
        assert_eq!(draft.tags, vec!["Work".to_owned()]);
        assert_eq!(draft.links.len(), 1);
    }
}
