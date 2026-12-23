//! Local full-data export. No network and no API-key extraction.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use chrono::{DateTime, Utc};
use eframe::egui::Context;
use pcc_core::{AppConfig, AppPaths, Result};
use pcc_integrations::endpoint_is_http;
use pcc_life::{
    GoalFilter, GoalStatusFilter, InventoryFilter, JournalFilter, ProjectFilter, WellnessFilter,
};
use pcc_tasks::{TaskFilter, TaskStatusFilter};
use serde_json::{Value, json};

use crate::app::PccApp;
use crate::sound::SoundEffect;
use crate::state::{DataExportJob, ToastKind, Workspace};

impl PccApp {
    /// Start a background export of every local data record and sanitized settings.
    pub(crate) fn export_all_data(&mut self, ctx: &Context) -> std::result::Result<(), String> {
        if self.data_export_job.is_some() {
            let message = "An export is already running.".to_owned();
            self.toast(ToastKind::Info, message.clone());
            return Err(message);
        }
        let paths = self.paths.clone();
        let config = self.config.clone();
        let (sender, receiver) = mpsc::channel();
        let repaint = ctx.clone();
        let handle = std::thread::Builder::new()
            .name("pcc-data-export".to_owned())
            .spawn(move || {
                let result = export_to_file(&paths, &config).map_err(|error| error.to_string());
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        match handle {
            Ok(handle) => {
                self.data_export_job = Some(DataExportJob {
                    receiver,
                    handle: Some(handle),
                });
                self.toast(ToastKind::Info, "Exporting all local data…");
                Ok(())
            }
            Err(error) => {
                let message = format!("Could not start the export: {error}");
                self.toast(ToastKind::Error, message.clone());
                Err(message)
            }
        }
    }

    pub(crate) fn poll_data_export(&mut self, ctx: &Context) {
        let result = match self
            .data_export_job
            .as_ref()
            .map(|job| job.receiver.try_recv())
        {
            Some(Ok(result)) => Some(result),
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                Some(Err("The export worker stopped unexpectedly.".to_owned()))
            }
            _ => None,
        };
        if let Some(result) = result {
            if let Some(job) = self.data_export_job.take()
                && let Some(handle) = job.handle
            {
                let _ = handle.join();
            }
            match result {
                Ok(path) => {
                    self.last_data_export = Some(path.clone());
                    self.play_sound(SoundEffect::Success);
                    self.toast(
                        ToastKind::Success,
                        format!("All data exported to {}", path.display()),
                    );
                }
                Err(error) => {
                    self.toast(ToastKind::Error, format!("Could not export data: {error}"))
                }
            }
        } else if self.data_export_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }
}

fn export_to_file(paths: &AppPaths, config: &AppConfig) -> Result<PathBuf> {
    // A separate connection keeps the export off the live UI connection.
    let workspace = Workspace::open(paths)?;
    let value = build_bundle(&workspace, config, paths)?;
    let directory = paths.full_export_dir();
    fs::create_dir_all(&directory).map_err(|error| {
        pcc_core::PccError::io("create export directory", directory.display(), error)
    })?;
    let stem = format!("pcc-full-export-{}", Utc::now().format("%Y%m%d-%H%M%S"));
    let mut path = directory.join(format!("{stem}.json"));
    let mut suffix = 1;
    while path.exists() {
        path = directory.join(format!("{stem}-{suffix}.json"));
        suffix += 1;
    }
    fs::write(
        &path,
        serde_json::to_string_pretty(&value).map_err(|error| {
            pcc_core::PccError::Database(format!("Serialize data export: {error}"))
        })?,
    )
    .map_err(|error| pcc_core::PccError::io("write data export", path.display(), error))?;
    Ok(path)
}

pub(crate) fn build_bundle(
    workspace: &Workspace,
    config: &AppConfig,
    paths: &AppPaths,
) -> Result<Value> {
    let today = chrono::Local::now().date_naive();
    let tasks = workspace.tasks.tasks(
        &TaskFilter {
            status: TaskStatusFilter::All,
            ..TaskFilter::default()
        },
        today,
    )?;
    let task_lists = workspace.tasks.lists()?;
    let task_categories = workspace.tasks.categories()?;
    let task_tags = workspace.tasks.all_tags()?;
    let saved_views = workspace.tasks.saved_views()?;
    let goals = workspace.goals.goals(&GoalFilter {
        status: GoalStatusFilter::All,
        ..GoalFilter::default()
    })?;
    let calendar_events = workspace.calendar.events()?;
    let journal_entries = workspace.journal.entries(&JournalFilter::default())?;
    let projects = workspace.projects.projects(&ProjectFilter::default())?;
    let mut project_sessions = Vec::new();
    let mut project_wrapups = Vec::new();
    for project in &projects {
        project_sessions.extend(workspace.projects.sessions(project.id)?);
        if let Some(wrapup) = workspace.projects.wrapup(project.id)? {
            project_wrapups.push(wrapup);
        }
    }
    let routines = workspace.wellness.routines(&WellnessFilter {
        include_archived: true,
        ..WellnessFilter::default()
    })?;
    let mut wellness_logs = Vec::new();
    for routine in &routines {
        wellness_logs.extend(workspace.wellness.logs(routine.id)?);
    }
    let ingredients = workspace.kitchen.ingredients()?;
    let recipes = workspace.kitchen.recipes()?;
    let meal_slots = workspace.kitchen.meal_slots()?;
    let start = chrono::NaiveDate::from_ymd_opt(2000, 1, 1).expect("valid date");
    let end = chrono::NaiveDate::from_ymd_opt(2100, 1, 1).expect("valid date");
    let meal_plan = workspace.kitchen.meal_plan_entries(start, end)?;
    let supplements = workspace.kitchen.supplements()?;
    let mut supplement_intakes = Vec::new();
    for supplement in &supplements {
        supplement_intakes.extend(workspace.kitchen.supplement_intakes(supplement.id)?);
    }
    let shopping = workspace.kitchen.shopping_items()?;
    let inventory_items = workspace.inventory.items(&InventoryFilter::default())?;
    let mut maintenance = Vec::new();
    for item in &inventory_items {
        maintenance.extend(workspace.inventory.maintenance(item.id)?);
    }
    let reminders = workspace.reminders.reminders()?;
    let mut reminder_logs = Vec::new();
    for reminder in &reminders {
        reminder_logs.extend(workspace.reminders.logs(reminder.id)?);
    }

    let mut settings = config.clone();
    if !settings.ai.endpoint.trim().is_empty() && !endpoint_is_http(&settings.ai.endpoint) {
        settings.ai.endpoint.clear();
    }
    settings.ai.external_requests_enabled = false;

    let attachments = attachment_paths(&paths.attachments_dir());
    let exported_at: DateTime<Utc> = Utc::now();
    Ok(json!({
        "format": "personal-command-center-full-export",
        "format_version": 1,
        "app_version": env!("CARGO_PKG_VERSION"),
        "sqlite_schema_version": pcc_storage::latest_version(),
        "config_schema_version": pcc_core::CONFIG_SCHEMA_VERSION,
        "exported_at": exported_at.to_rfc3339(),
        "data": {
            "tasks": {
                "lists": task_lists,
                "categories": task_categories,
                "tags": task_tags,
                "saved_views": saved_views,
                "items": tasks,
            },
            "goals": goals,
            "calendar": {
                "events": calendar_events,
            },
            "journal": {
                "entries": journal_entries,
            },
            "projects": {
                "projects": projects,
                "sessions": project_sessions,
                "wrapups": project_wrapups,
            },
            "wellness": {
                "routines": routines,
                "logs": wellness_logs,
            },
            "kitchen": {
                "ingredients": ingredients,
                "recipes": recipes,
                "meal_slots": meal_slots,
                "meal_plan": meal_plan,
                "supplements": supplements,
                "supplement_intakes": supplement_intakes,
                "shopping": shopping,
            },
            "inventory": {
                "items": inventory_items,
                "maintenance": maintenance,
            },
            "reminders": {
                "reminders": reminders,
                "logs": reminder_logs,
            },
        },
        "settings": settings,
        "attachments": attachments,
        "notes": [
            "API keys are stored in the operating-system keyring and are not included.",
            "Attachments are listed by relative path; copy the attachments directory separately if it contains files.",
        ],
    }))
}

/// Build a gzip-compressed tar of the managed attachments, or `None` when there
/// are no files. Archive paths are rooted at `attachments/`.
pub(crate) fn attachments_archive(paths: &AppPaths) -> Result<Option<Vec<u8>>> {
    use flate2::Compression;
    use flate2::write::GzEncoder;

    let root = paths.attachments_dir();
    let files = attachment_paths(&root);
    if files.is_empty() {
        return Ok(None);
    }
    let encoder = GzEncoder::new(Vec::new(), Compression::default());
    let mut archive = tar::Builder::new(encoder);
    for relative in files {
        let source = root.join(&relative);
        let mut file = fs::File::open(&source)
            .map_err(|error| pcc_core::PccError::io("read attachment", source.display(), error))?;
        let name = Path::new("attachments").join(&relative);
        archive.append_file(&name, &mut file).map_err(|error| {
            pcc_core::PccError::io("archive attachment", source.display(), error)
        })?;
    }
    let encoder = archive.into_inner().map_err(|error| {
        pcc_core::PccError::Database(format!("Finalize attachment archive: {error}"))
    })?;
    let bytes = encoder.finish().map_err(|error| {
        pcc_core::PccError::Database(format!("Compress attachment archive: {error}"))
    })?;
    Ok(Some(bytes))
}

fn attachment_paths(root: &Path) -> Vec<String> {
    fn walk(root: &Path, current: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(current) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if let Ok(relative) = path.strip_prefix(root) {
                out.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut paths = Vec::new();
    walk(root, root, &mut paths);
    paths.sort();
    paths
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pcc_core::AppPaths;
    use pcc_life::{ProjectDraft, ProjectStatus, ReminderDraft, ReminderSchedule};

    use super::*;

    #[test]
    fn full_export_contains_every_module_and_redacts_non_url_ai_endpoints() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("data-export-{}", uuid::Uuid::new_v4()));
        let paths = AppPaths::from_roots(root.join("config"), root.join("data"));
        let workspace = Workspace::open(&paths).expect("workspace");
        workspace
            .reminders
            .create_reminder(
                ReminderDraft {
                    title: "Export check-in".to_owned(),
                    notes: String::new(),
                    schedule: ReminderSchedule::Daily,
                    time_minute: 8 * 60,
                    enabled: true,
                    target_module: None,
                },
                Utc::now(),
            )
            .expect("reminder");
        let project = workspace
            .projects
            .create_project(
                ProjectDraft {
                    name: "Export wrap-up".to_owned(),
                    ..ProjectDraft::new()
                },
                Utc::now(),
            )
            .expect("project");
        workspace
            .projects
            .set_status(project.id, ProjectStatus::Completed, Utc::now())
            .expect("complete project");
        fs::create_dir_all(paths.attachments_dir()).expect("attachments dir");
        fs::write(paths.attachments_dir().join("note.txt"), b"attachment body")
            .expect("attachment");
        let archive = attachments_archive(&paths)
            .expect("archive")
            .expect("attachments archive");
        assert_eq!(&archive[..2], &[0x1f, 0x8b], "gzip magic");
        let mut config = AppConfig::default();
        config.ai.endpoint = "sk-secret-value".to_owned();
        let bundle = build_bundle(&workspace, &config, &paths).expect("bundle");
        assert_eq!(bundle["format"], "personal-command-center-full-export");
        for key in [
            "tasks",
            "goals",
            "calendar",
            "journal",
            "projects",
            "wellness",
            "kitchen",
            "inventory",
            "reminders",
        ] {
            assert!(
                bundle["data"].get(key).is_some(),
                "missing export section {key}"
            );
        }
        assert_eq!(
            bundle["data"]["reminders"]["reminders"]
                .as_array()
                .expect("reminders")
                .len(),
            1
        );
        assert_eq!(
            bundle["data"]["projects"]["wrapups"]
                .as_array()
                .expect("project wrapups")
                .len(),
            1
        );
        assert_eq!(bundle["settings"]["ai"]["endpoint"], "");
        assert!(!bundle.to_string().contains("sk-secret-value"));
        assert_eq!(
            bundle["data"]["projects"]["wrapups"]
                .as_array()
                .expect("project wrapups")
                .len(),
            1
        );
        assert!(
            bundle["attachments"]
                .as_array()
                .expect("attachments")
                .iter()
                .any(|item| item == "note.txt")
        );
        let _ = fs::remove_dir_all(root);
    }
}
