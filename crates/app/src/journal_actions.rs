//! Journal loading, autosave, navigation and Markdown export.

use std::fs;
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use eframe::egui::{self, Context};
use pcc_core::{JOURNAL_MODULE, PccError};
use pcc_life::{JournalEntry, JournalEntryDraft, render_markdown};
use pcc_tasks::{DueFilter, TaskFilter, TaskStatusFilter};

use crate::app::PccApp;
use crate::confirm::ConfirmDialog;
use crate::state::ToastKind;

const AUTOSAVE_DELAY: Duration = Duration::from_millis(900);

impl PccApp {
    pub(crate) fn ensure_journal(&mut self) {
        let entries_version = self.journal.entries_version;
        if entries_version != Some(self.data_version) {
            let result = if let Ok(workspace) = &self.workspace {
                (|| -> pcc_core::Result<_> {
                    let entries = workspace.journal.entries(&Default::default())?;
                    let tasks = workspace.tasks.tasks(
                        &TaskFilter {
                            status: TaskStatusFilter::All,
                            due: DueFilter::Any,
                            limit: Some(500),
                            ..TaskFilter::default()
                        },
                        self.current_date,
                    )?;
                    Ok((entries, tasks))
                })()
            } else {
                return;
            };
            match result {
                Ok((mut entries, tasks)) => {
                    sort_entries(&mut entries);
                    self.journal.entries = entries;
                    self.journal.link_tasks = tasks;
                }
                Err(error) => self.toast(
                    ToastKind::Error,
                    format!("Could not load journal data: {error}"),
                ),
            }
            self.journal.entries_version = Some(self.data_version);
        }
        if !self.journal.initialized {
            let date = self.journal.selected_date;
            self.load_journal_date(date);
        }
    }

    pub(crate) fn go_to_journal(&mut self, date: NaiveDate) {
        if self.journal.selected_date != date {
            self.select_journal_date(date);
        }
        self.navigate_to(JOURNAL_MODULE);
    }

    pub(crate) fn select_journal_date(&mut self, date: NaiveDate) {
        if date == self.journal.selected_date {
            return;
        }
        if self.journal.dirty && self.save_journal_now().is_err() {
            return;
        }
        self.load_journal_date(date);
    }

    pub(crate) fn journal_prev(&mut self) {
        if let Some(date) = self.journal.selected_date.pred_opt() {
            self.select_journal_date(date);
        }
    }

    pub(crate) fn journal_next(&mut self) {
        if let Some(date) = self.journal.selected_date.succ_opt() {
            self.select_journal_date(date);
        }
    }

    pub(crate) fn journal_today(&mut self) {
        self.select_journal_date(self.current_date);
    }

    pub(crate) fn journal_mark_dirty(&mut self) {
        self.journal.dirty = true;
        self.journal.last_edit = Some(Instant::now());
        self.journal.error = None;
    }

    pub(crate) fn tick_journal_save(&mut self, ctx: &Context) {
        if !self.journal.dirty {
            return;
        }
        let elapsed = self
            .journal
            .last_edit
            .map(|instant| instant.elapsed())
            .unwrap_or(AUTOSAVE_DELAY);
        if elapsed >= AUTOSAVE_DELAY {
            let _ = self.save_journal_now();
        } else {
            ctx.request_repaint_after(AUTOSAVE_DELAY - elapsed);
        }
    }

    pub(crate) fn flush_journal_now(&mut self) {
        if self.journal.dirty {
            let _ = self.save_journal_now();
        }
    }

    pub(crate) fn save_journal_now(&mut self) -> Result<(), String> {
        let has_content = !self.journal.title.trim().is_empty()
            || !self.journal.body.trim().is_empty()
            || !self.journal.tags_text.trim().is_empty()
            || !self.journal.links.is_empty();
        if !has_content && self.journal.entry_id.is_none() {
            self.journal.dirty = false;
            self.journal.error = None;
            return Ok(());
        }
        let draft = JournalEntryDraft {
            entry_date: self.journal.selected_date,
            title: self.journal.title.clone(),
            body: self.journal.body.clone(),
            tags: self
                .journal
                .tags_text
                .split(',')
                .map(str::trim)
                .filter(|tag| !tag.is_empty())
                .map(str::to_owned)
                .collect(),
            links: self.journal.links.clone(),
        };
        let result = {
            let Ok(workspace) = &self.workspace else {
                return Err("The database is unavailable.".to_owned());
            };
            workspace.journal.save_entry(draft, crate::state::now_utc())
        };
        match result {
            Ok(entry) => {
                self.journal.entry_id = Some(entry.id);
                self.journal.links = entry.links.clone();
                self.replace_journal_list_entry(entry);
                self.journal.dirty = false;
                self.journal.last_saved = Some(Instant::now());
                self.journal.error = None;
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                self.journal.error = Some(message.clone());
                self.journal.last_edit = Some(Instant::now());
                Err(message)
            }
        }
    }

    pub(crate) fn export_journal_markdown(&mut self) {
        if self.journal.dirty && self.save_journal_now().is_err() {
            return;
        }
        let entries = self.journal.entries.clone();
        if entries.is_empty() {
            self.toast(ToastKind::Info, "There are no journal entries to export.");
            return;
        }
        let directory = self.paths.journal_export_dir();
        let result = (|| -> pcc_core::Result<usize> {
            fs::create_dir_all(&directory).map_err(|error| {
                PccError::io(
                    "create journal export directory",
                    directory.display(),
                    error,
                )
            })?;
            for entry in &entries {
                let path = directory.join(format!("{}.md", entry.entry_date));
                let temporary = directory.join(format!(".{}.tmp", entry.entry_date));
                fs::write(&temporary, render_markdown(entry)).map_err(|error| {
                    PccError::io("write journal export", temporary.display(), error)
                })?;
                fs::rename(&temporary, &path).map_err(|error| {
                    PccError::io("publish journal export", path.display(), error)
                })?;
            }
            Ok(entries.len())
        })();
        match result {
            Ok(count) => self.toast(
                ToastKind::Success,
                format!(
                    "Exported {} journal {} to {}.",
                    count,
                    if count == 1 { "entry" } else { "entries" },
                    directory.display()
                ),
            ),
            Err(error) => self.toast(
                ToastKind::Error,
                format!("Could not export the journal: {error}"),
            ),
        }
    }

    pub(crate) fn write_journal_to_obsidian(&mut self, ctx: &Context) {
        if self.journal.dirty && self.save_journal_now().is_err() {
            return;
        }
        let date = self.journal.selected_date;
        let Some(entry) = self
            .journal
            .entries
            .iter()
            .find(|entry| entry.entry_date == date)
            .cloned()
        else {
            self.toast(
                ToastKind::Info,
                "Write something in the journal before sending it to Obsidian.",
            );
            return;
        };
        let vault = self.config.journal.obsidian_vault.trim().to_owned();
        if vault.is_empty() {
            self.toast(
                ToastKind::Info,
                "Set an Obsidian vault path in Settings → Journal prompts first.",
            );
            return;
        }
        let folder = self.config.journal.obsidian_folder.clone();
        let result = (|| -> Result<(PathBuf, bool), String> {
            let directory = obsidian_note_directory(Path::new(&vault), &folder)?;
            fs::create_dir_all(&directory).map_err(|error| {
                format!("Create Obsidian folder {}: {error}", directory.display())
            })?;
            let path = directory.join(format!("{}.md", date.format("%Y-%m-%d")));
            if path.exists() {
                return Ok((path, true));
            }
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|error| format!("Create Obsidian note {}: {error}", path.display()))?;
            file.write_all(render_markdown(&entry).as_bytes())
                .map_err(|error| format!("Write Obsidian note {}: {error}", path.display()))?;
            Ok((path, false))
        })();
        match result {
            Ok((path, existed)) => {
                let uri = obsidian_open_uri(&path);
                ctx.open_url(egui::OpenUrl::new_tab(uri));
                self.toast(
                    ToastKind::Success,
                    if existed {
                        format!(
                            "Opened Obsidian note {}. Existing notes are never overwritten.",
                            path.display()
                        )
                    } else {
                        format!("Wrote and opened Obsidian note {}.", path.display())
                    },
                );
            }
            Err(error) => self.toast(ToastKind::Error, error),
        }
    }

    pub(crate) fn ask_delete_current_journal(&mut self) {
        let Some(entry_id) = self.journal.entry_id else {
            return;
        };
        let entry = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.journal.entry(entry_id)
        };
        if let Ok(Some(entry)) = entry {
            self.ask_delete_journal_entry(&entry);
        } else {
            self.toast(
                ToastKind::Error,
                "That journal entry could not be loaded for deletion.",
            );
        }
    }

    pub(crate) fn ask_delete_journal_entry(&mut self, entry: &JournalEntry) {
        self.search.close();
        self.task_editor = None;
        self.organizer = None;
        self.goal_editor = None;
        self.milestone_editor = None;
        self.event_editor = None;
        self.confirm = Some(ConfirmDialog::delete_journal_entry(entry));
    }

    pub(crate) fn delete_journal_entry(&mut self, id: pcc_life::JournalEntryId) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.journal.delete_entry(id)
        };
        match result {
            Ok(()) => {
                self.journal.entries.retain(|entry| entry.id != id);
                self.clear_journal_editor();
                self.toast(ToastKind::Success, "Journal entry deleted.");
            }
            Err(error) => {
                self.journal.error = Some(error.to_string());
                self.toast(ToastKind::Error, error.to_string());
            }
        }
    }

    fn load_journal_date(&mut self, date: NaiveDate) {
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.journal.entry_for_date(date)
        };
        match result {
            Ok(entry) => {
                self.journal.selected_date = date;
                self.apply_journal_entry(entry);
                self.journal.initialized = true;
                self.journal.dirty = false;
                self.journal.error = None;
                self.journal.last_edit = None;
            }
            Err(error) => {
                self.journal.selected_date = date;
                self.clear_journal_editor();
                self.journal.error = Some(error.to_string());
            }
        }
    }

    fn apply_journal_entry(&mut self, entry: Option<JournalEntry>) {
        match entry {
            Some(entry) => {
                self.journal.entry_id = Some(entry.id);
                self.journal.title = entry.title;
                self.journal.body = entry.body;
                self.journal.tags_text = entry.tags.join(", ");
                self.journal.links = entry.links;
            }
            None => self.clear_journal_editor(),
        }
    }

    fn clear_journal_editor(&mut self) {
        self.journal.entry_id = None;
        self.journal.title.clear();
        self.journal.body.clear();
        self.journal.tags_text.clear();
        self.journal.links.clear();
        self.journal.dirty = false;
        self.journal.last_edit = None;
        self.journal.error = None;
    }

    fn replace_journal_list_entry(&mut self, entry: JournalEntry) {
        if let Some(existing) = self
            .journal
            .entries
            .iter_mut()
            .find(|existing| existing.id == entry.id || existing.entry_date == entry.entry_date)
        {
            *existing = entry;
        } else {
            self.journal.entries.push(entry);
        }
        sort_entries(&mut self.journal.entries);
    }
}

fn sort_entries(entries: &mut [JournalEntry]) {
    entries.sort_by(|left, right| {
        right
            .entry_date
            .cmp(&left.entry_date)
            .then_with(|| right.updated_at.cmp(&left.updated_at))
    });
}

fn obsidian_note_directory(vault: &Path, folder: &str) -> Result<PathBuf, String> {
    if !vault.is_absolute() {
        return Err("The Obsidian vault path must be absolute.".to_owned());
    }
    if !vault.is_dir() {
        return Err(format!(
            "The Obsidian vault path {} is not an existing directory.",
            vault.display()
        ));
    }
    let folder = folder.trim();
    let folder = if folder.is_empty() {
        "PCC Journal"
    } else {
        folder
    };
    let mut directory = vault.to_path_buf();
    for component in Path::new(folder).components() {
        match component {
            Component::Normal(part) => directory.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(
                    "The Obsidian subfolder must be a relative path without '..'.".to_owned(),
                );
            }
        }
    }
    Ok(directory)
}

fn obsidian_open_uri(path: &Path) -> String {
    format!(
        "obsidian://open?path={}",
        percent_encode(&path.to_string_lossy())
    )
}

fn percent_encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obsidian_folder_is_relative_and_contained() {
        let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("obsidian-vault-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).expect("create vault");
        let directory = obsidian_note_directory(&base, "PCC Journal/Daily").expect("folder");
        assert_eq!(directory, base.join("PCC Journal").join("Daily"));
        assert!(obsidian_note_directory(&base, "../escape").is_err());
        assert!(obsidian_note_directory(Path::new("relative/vault"), "PCC Journal").is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn obsidian_uri_encodes_spaces() {
        let uri = obsidian_open_uri(Path::new("/home/me/My Vault/PCC Journal/2026-12-23.md"));
        assert!(uri.starts_with("obsidian://open?path="));
        assert!(uri.contains("My%20Vault"));
        assert!(uri.ends_with("2026-12-23.md"));
    }
}
