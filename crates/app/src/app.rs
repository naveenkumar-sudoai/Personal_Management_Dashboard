//! Desktop application state, shell orchestration and task mutations.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use eframe::egui::{self, Context, Frame, RichText, ViewportCommand};
use pcc_core::{
    AppConfig, AppPaths, ConfigStore, HOME_MODULE, ModuleDefinition, PLANNING_MODULE,
    SETTINGS_MODULE, module,
};
use pcc_integrations::{
    AiCredentialStore, AutostartService, AutostartStatus, PersistentCredentialStore,
};
use pcc_storage::IntegrityReport;
use pcc_tasks::{TaskFilter, TaskStatusFilter};
use pcc_updates::InstallLayout;

use crate::backup;
use crate::calendar_editor::EventEditorState;
use crate::confirm::ConfirmDialog;
use crate::goal_editor::{GoalEditorState, MilestoneEditorState};
use crate::inventory_editors::{InventoryItemEditorState, InventoryMaintenanceEditorState};
use crate::kitchen_editors::{
    IngredientEditorState, MealSlotEditorState, RecipeEditorState, SupplementEditorState,
};
use crate::organizer::OrganizerState;
use crate::project_editor::{ProjectEditorState, ProjectMilestoneEditorState};
use crate::project_wrapup::ProjectWrapUpState;
use crate::reminder_editor::ReminderEditorState;
use crate::routine_editor::RoutineEditorState;
use crate::saved_view_editor::SavedViewEditorState;
use crate::search::SearchState;
use crate::session_editor::SessionEditorState;
use crate::sound::SoundPlayer;
use crate::state::{
    AiChatState, AiJob, BackupFileInfo, BackupJob, CalendarState, DataExportJob, GithubBackupState,
    GoalState, IntegrityJob, InventoryState, JournalState, KitchenState, PlanningState,
    ProjectState, RemindersState, RestoreJob, TaskSummary, Toast, ToastKind, VoiceState,
    WellnessState, Workspace, error_text, today_local,
};
use crate::task_editor::TaskEditorState;
use crate::theme::{self, Palette};
use crate::ui;
use crate::update::{UpdateJob, UpdatePhase, UpdateState};

/// Startup data handed from `main` to the eframe application.
pub(crate) struct Boot {
    pub(crate) paths: AppPaths,
    pub(crate) config: AppConfig,
    pub(crate) config_store: ConfigStore,
    pub(crate) config_load_error: Option<String>,
}

/// Quick-capture input on Home.
#[derive(Default)]
pub(crate) struct HomeState {
    pub(crate) quick_capture: String,
}

/// The running desktop application.
pub(crate) struct PccApp {
    pub(crate) paths: AppPaths,
    pub(crate) config: AppConfig,
    pub(crate) config_store: ConfigStore,
    pub(crate) config_load_error: Option<String>,
    pub(crate) config_save_error: Option<String>,
    pub(crate) config_writable: bool,
    pub(crate) config_dirty: bool,
    pub(crate) config_last_change: Option<Instant>,
    applied_appearance: Option<pcc_core::AppearanceConfig>,
    nav_fade_start: Instant,
    pub(crate) current_module: String,
    pub(crate) workspace: std::result::Result<Workspace, String>,
    pub(crate) startup_service: std::result::Result<AutostartService, String>,
    pub(crate) startup_status: std::result::Result<AutostartStatus, String>,
    pub(crate) startup_error: Option<String>,
    pub(crate) data_version: u64,
    pub(crate) current_date: NaiveDate,
    pub(crate) summary: TaskSummary,
    pub(crate) summary_version: Option<u64>,
    pub(crate) planning: PlanningState,
    pub(crate) goal_state: GoalState,
    pub(crate) goal_editor: Option<GoalEditorState>,
    pub(crate) milestone_editor: Option<MilestoneEditorState>,
    pub(crate) calendar: CalendarState,
    pub(crate) event_editor: Option<EventEditorState>,
    pub(crate) journal: JournalState,
    pub(crate) projects: ProjectState,
    pub(crate) project_editor: Option<ProjectEditorState>,
    pub(crate) project_milestone_editor: Option<ProjectMilestoneEditorState>,
    pub(crate) project_wrapup: Option<ProjectWrapUpState>,
    pub(crate) session_editor: Option<SessionEditorState>,
    pub(crate) wellness: WellnessState,
    pub(crate) routine_editor: Option<RoutineEditorState>,
    pub(crate) kitchen: KitchenState,
    pub(crate) saved_view_editor: Option<SavedViewEditorState>,
    pub(crate) ai_credentials: Arc<dyn AiCredentialStore>,
    pub(crate) ai_chat: AiChatState,
    pub(crate) ai_job: Option<AiJob>,
    pub(crate) voice: VoiceState,
    pub(crate) ingredient_editor: Option<IngredientEditorState>,
    pub(crate) recipe_editor: Option<RecipeEditorState>,
    pub(crate) supplement_editor: Option<SupplementEditorState>,
    pub(crate) meal_slot_editor: Option<MealSlotEditorState>,
    pub(crate) inventory: InventoryState,
    pub(crate) inventory_editor: Option<InventoryItemEditorState>,
    pub(crate) reminders: RemindersState,
    pub(crate) github_backup: GithubBackupState,
    pub(crate) reminder_editor: Option<ReminderEditorState>,
    pub(crate) sounds: SoundPlayer,
    pub(crate) maintenance_editor: Option<InventoryMaintenanceEditorState>,
    pub(crate) home: HomeState,
    pub(crate) search: SearchState,
    pub(crate) task_editor: Option<TaskEditorState>,
    pub(crate) organizer: Option<OrganizerState>,
    pub(crate) confirm: Option<ConfirmDialog>,
    pub(crate) toast: Option<Toast>,
    pub(crate) backup_job: Option<BackupJob>,
    pub(crate) integrity_job: Option<IntegrityJob>,
    pub(crate) restore_job: Option<RestoreJob>,
    pub(crate) last_backup: Option<BackupFileInfo>,
    pub(crate) last_data_export: Option<PathBuf>,
    pub(crate) data_export_job: Option<DataExportJob>,
    pub(crate) last_integrity: Option<std::result::Result<IntegrityReport, String>>,
    pub(crate) install_layout: Option<InstallLayout>,
    pub(crate) update_state: UpdateState,
    pub(crate) update_job: Option<UpdateJob>,
    force_initial_maximize: bool,
}

impl PccApp {
    /// Build the application. Initialization failures are stored and rendered in
    /// a recoverable error screen instead of panicking.
    pub(crate) fn new(cc: &eframe::CreationContext<'_>, boot: Boot) -> Self {
        let Boot {
            paths,
            config,
            config_store,
            config_load_error,
        } = boot;

        let workspace = Workspace::open(&paths).map_err(error_text);
        let install_layout = InstallLayout::detect_current(&crate::update::current_version());
        let startup_service = AutostartService::system().map_err(error_text);
        let startup_status = match &startup_service {
            Ok(service) => service.status().map_err(error_text),
            Err(error) => Err(error.clone()),
        };
        let current_module = if config.module_visible(&config.navigation.last_module) {
            config.navigation.last_module.clone()
        } else {
            HOME_MODULE.to_owned()
        };
        let current_date = today_local();
        let last_backup = backup::latest_backup(&paths.backup_dir());
        let force_initial_maximize =
            config.window.start_maximized && !paths.window_state_file().exists();

        let sounds = SoundPlayer::new(paths.sounds_dir());
        let mut app = Self {
            paths,
            config,
            config_store,
            config_load_error: config_load_error.clone(),
            config_save_error: None,
            config_writable: config_load_error.is_none(),
            config_dirty: false,
            config_last_change: None,
            applied_appearance: None,
            nav_fade_start: Instant::now(),
            current_module,
            workspace,
            startup_service,
            startup_status,
            startup_error: None,
            data_version: 0,
            current_date,
            summary: TaskSummary::default(),
            summary_version: None,
            planning: PlanningState::default(),
            goal_state: GoalState::default(),
            goal_editor: None,
            milestone_editor: None,
            calendar: CalendarState::new(current_date),
            event_editor: None,
            journal: JournalState::new(current_date),
            projects: ProjectState::new(),
            project_editor: None,
            project_milestone_editor: None,
            project_wrapup: None,
            session_editor: None,
            wellness: WellnessState::new(),
            routine_editor: None,
            kitchen: KitchenState::new(current_date),
            saved_view_editor: None,
            ai_credentials: Arc::new(PersistentCredentialStore::system()),
            ai_chat: AiChatState::default(),
            ai_job: None,
            voice: VoiceState::default(),
            ingredient_editor: None,
            recipe_editor: None,
            supplement_editor: None,
            meal_slot_editor: None,
            inventory: InventoryState::new(),
            inventory_editor: None,
            reminders: RemindersState::default(),
            reminder_editor: None,
            github_backup: GithubBackupState::default(),
            sounds,
            maintenance_editor: None,
            home: HomeState::default(),
            search: SearchState::default(),
            task_editor: None,
            organizer: None,
            confirm: None,
            toast: None,
            backup_job: None,
            integrity_job: None,
            restore_job: None,
            last_backup,
            last_data_export: None,
            data_export_job: None,
            last_integrity: None,
            install_layout,
            update_state: UpdateState::default(),
            update_job: None,
            force_initial_maximize,
        };

        // A release update changes versions/<version>, but the opt-in autostart
        // entry must keep using the stable launcher. Repair an existing managed
        // entry created by an older version; never create or touch unmanaged files.
        let autostart_refresh = match (
            &app.startup_service,
            &app.startup_status,
            &app.install_layout,
        ) {
            (Ok(service), Ok(AutostartStatus::Enabled), Some(layout)) => {
                service.refresh_managed_executable(&layout.current_executable())
            }
            _ => Ok(false),
        };
        if let Err(error) = autostart_refresh {
            app.startup_error = Some(format!(
                "The managed autostart entry could not be moved to the stable launcher: {error}"
            ));
        }

        app.apply_theme_if_needed(&cc.egui_ctx);
        app.ensure_data();
        app.schedule_automatic_backup(&cc.egui_ctx);
        if let Some(error) = workspace_error(&app.workspace) {
            app.toast(ToastKind::Error, error);
        }
        app
    }

    fn apply_theme_if_needed(&mut self, ctx: &Context) {
        if self.applied_appearance.as_ref() != Some(&self.config.appearance) {
            theme::apply(ctx, &self.config.appearance);
            self.applied_appearance = Some(self.config.appearance.clone());
        }
    }

    pub(crate) fn palette(&self) -> Palette {
        Palette::from_appearance(&self.config.appearance)
    }

    pub(crate) fn visible_modules(&self) -> Vec<ModuleDefinition> {
        self.config
            .navigation
            .modules
            .iter()
            .filter(|preference| preference.visible)
            .filter_map(|preference| module(&preference.id).copied())
            .collect()
    }

    pub(crate) fn current_module_definition(&self) -> Option<ModuleDefinition> {
        module(&self.current_module).copied()
    }

    pub(crate) fn navigate_to(&mut self, module_id: &str) {
        if !self.config.module_visible(module_id) || module(module_id).is_none() {
            return;
        }
        self.close_other_modals();
        if self.current_module != module_id {
            self.current_module = module_id.to_owned();
            self.nav_fade_start = Instant::now();
        }
        self.config.navigation.last_module = module_id.to_owned();
        self.mark_config_dirty();
    }

    pub(crate) fn toggle_ai_panel(&mut self) {
        self.config.ai.panel_open = !self.config.ai.panel_open;
        self.mark_config_dirty();
    }

    pub(crate) fn open_search(&mut self) {
        if self.has_modal() {
            return;
        }
        self.search.open();
    }

    pub(crate) fn has_modal(&self) -> bool {
        self.task_editor.is_some()
            || self.organizer.is_some()
            || self.goal_editor.is_some()
            || self.milestone_editor.is_some()
            || self.event_editor.is_some()
            || self.project_editor.is_some()
            || self.project_milestone_editor.is_some()
            || self.project_wrapup.is_some()
            || self.session_editor.is_some()
            || self.routine_editor.is_some()
            || self.saved_view_editor.is_some()
            || self.ingredient_editor.is_some()
            || self.recipe_editor.is_some()
            || self.supplement_editor.is_some()
            || self.meal_slot_editor.is_some()
            || self.inventory_editor.is_some()
            || self.maintenance_editor.is_some()
            || self.reminder_editor.is_some()
            || self.saved_view_editor.is_some()
            || self.confirm.is_some()
            || self.search.open
    }

    pub(crate) fn mark_config_dirty(&mut self) {
        if self.config_writable {
            self.config_dirty = true;
            self.config_last_change = Some(Instant::now());
        }
    }

    fn ensure_current_date(&mut self) {
        let today = today_local();
        if today != self.current_date {
            self.current_date = today;
            self.data_version = self.data_version.wrapping_add(1);
            self.toast(
                ToastKind::Info,
                "The date changed. Daily views were refreshed.",
            );
        }
    }

    pub(crate) fn ensure_data(&mut self) {
        if self.workspace.is_err() {
            return;
        }
        let today = self.current_date;

        if self.summary_version != Some(self.data_version) {
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                TaskSummary::load(&workspace.tasks, today)
            };
            match result {
                Ok(summary) => {
                    self.summary = summary;
                    self.planning.prune_filters(&self.summary);
                }
                Err(error) => {
                    self.toast(
                        ToastKind::Error,
                        format!("Could not refresh task summary: {error}"),
                    );
                }
            }
            self.summary_version = Some(self.data_version);
        }

        let key = self.planning.key(self.data_version);
        if self.planning.loaded_key.as_ref() != Some(&key) {
            let filter = self.planning.effective_filter();
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                workspace.tasks.tasks(&filter, today)
            };
            match result {
                Ok(tasks) => {
                    self.planning.tasks = tasks;
                    self.planning.prune_selection();
                }
                Err(error) => {
                    self.toast(ToastKind::Error, format!("Could not load tasks: {error}"));
                }
            }
            self.planning.loaded_key = Some(key);
        }

        if self.goal_state.loaded_version != Some(self.data_version) {
            let result = {
                let Ok(workspace) = &self.workspace else {
                    return;
                };
                self.goal_state.refresh(&workspace.goals, self.data_version)
            };
            if let Err(error) = result {
                self.toast(
                    ToastKind::Error,
                    format!("Could not refresh goals: {error}"),
                );
                self.goal_state.loaded_version = Some(self.data_version);
            }
        }

        self.ensure_calendar();
        self.ensure_journal();
        self.ensure_projects();
        self.ensure_wellness();
        self.ensure_kitchen();
        self.ensure_inventory();
        self.ensure_reminders();
        self.ensure_saved_views();

        self.refresh_search_results();
    }

    fn refresh_search_results(&mut self) {
        if !self.search.open {
            return;
        }
        let query = self.search.query.trim().to_owned();
        if query.is_empty() {
            self.search.tasks.clear();
            self.search.loaded_key = None;
            self.search.error = None;
            return;
        }

        let key = (query.clone(), self.data_version);
        if self.search.loaded_key.as_ref() == Some(&key) {
            return;
        }
        let result = {
            let Ok(workspace) = &self.workspace else {
                return;
            };
            workspace.tasks.tasks(
                &TaskFilter {
                    status: TaskStatusFilter::All,
                    search: Some(query),
                    limit: Some(30),
                    ..TaskFilter::default()
                },
                self.current_date,
            )
        };
        match result {
            Ok(tasks) => {
                self.search.tasks = tasks;
                self.search.error = None;
            }
            Err(error) => {
                self.search.tasks.clear();
                self.search.error = Some(format!("Search failed: {error}"));
            }
        }
        self.search.loaded_key = Some(key);
    }

    fn tick_config_save(&mut self, ctx: &Context) {
        if !self.config_dirty || !self.config_writable {
            return;
        }
        let due = self
            .config_last_change
            .map(|last| last.elapsed() >= Duration::from_millis(350))
            .unwrap_or(true);
        if due {
            self.config_dirty = false;
            self.config_last_change = None;
            self.config.normalize();
            match self.config_store.save(&self.config) {
                Ok(()) => self.config_save_error = None,
                Err(error) => self.config_save_error = Some(error.to_string()),
            }
        } else {
            ctx.request_repaint_after(Duration::from_millis(350));
        }
    }

    fn flush_config_now(&mut self) {
        if self.config_dirty && self.config_writable {
            self.config.normalize();
            if let Err(error) = self.config_store.save(&self.config) {
                self.config_save_error = Some(error.to_string());
                eprintln!("Could not save configuration on exit: {error}");
            }
            self.config_dirty = false;
        }
    }

    fn show_config_notice(&mut self, ui: &mut egui::Ui) {
        let message = if self.config_load_error.is_some() {
            "The settings file could not be read. Changes in this session will not be saved, so              the existing file stays untouched."
        } else if self.config_save_error.is_some() {
            "The latest settings could not be saved. The previous configuration file was left in              place."
        } else {
            return;
        };
        let palette = self.palette();
        let error = self
            .config_load_error
            .clone()
            .or_else(|| self.config_save_error.clone())
            .unwrap_or_default();
        let mut open_settings = false;
        egui::Panel::top("pcc_config_notice")
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(palette.warning.gamma_multiply(0.13))
                    .inner_margin(egui::Margin::symmetric(22, 8)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("!")
                            .size(13.0)
                            .color(palette.warning)
                            .strong(),
                    );
                    ui.label(RichText::new(message).size(11.5).color(palette.text))
                        .on_hover_text(error);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Open Settings")
                                        .size(11.0)
                                        .color(palette.warning),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            open_settings = true;
                        }
                    });
                });
            });
        if open_settings {
            self.navigate_to(SETTINGS_MODULE);
        }
    }

    fn render_current_view(&mut self, ui: &mut egui::Ui, palette: &Palette) {
        let current_module = self.current_module.clone();
        let fade = ui::ease_in_out(self.nav_fade_start.elapsed().as_secs_f32() / 0.22);
        if fade < 1.0 {
            ui.ctx().request_repaint();
        }
        egui::CentralPanel::default()
            .frame(ui::content_frame(palette))
            .show(ui, |ui| {
                ui::paint_workspace_backdrop(ui, palette);
                ui.set_opacity(fade);
                match current_module.as_str() {
                    pcc_core::HOME_MODULE => self.home_view(ui),
                    PLANNING_MODULE => self.planning_view(ui),
                    pcc_core::CALENDAR_MODULE => self.calendar_view(ui),
                    pcc_core::REMINDERS_MODULE => self.reminders_view(ui),
                    pcc_core::JOURNAL_MODULE => self.journal_view(ui),
                    pcc_core::PROJECTS_MODULE => self.projects_view(ui),
                    pcc_core::WELLNESS_MODULE => self.wellness_view(ui),
                    pcc_core::KITCHEN_MODULE => self.kitchen_view(ui),
                    pcc_core::INVENTORY_MODULE => self.inventory_view(ui),
                    pcc_core::AI_MODULE => self.assistant_view(ui),
                    SETTINGS_MODULE => self.settings_view(ui),
                    other => self.planned_view(ui, other),
                }
            });
    }

    fn retry_workspace(&mut self, ctx: &Context) {
        match Workspace::open(&self.paths) {
            Ok(workspace) => {
                self.workspace = Ok(workspace);
                self.summary = TaskSummary::default();
                self.summary_version = None;
                self.goal_state = GoalState::default();
                self.calendar = CalendarState::new(self.current_date);
                self.journal = JournalState::new(self.current_date);
                self.projects = ProjectState::new();
                self.wellness = WellnessState::new();
                self.kitchen = KitchenState::new(self.current_date);
                self.inventory = InventoryState::new();
                self.reminders = RemindersState::default();
                self.planning.loaded_key = None;
                self.data_version = self.data_version.wrapping_add(1);
                self.toast(ToastKind::Success, "Local data opened.");
                self.schedule_automatic_backup(ctx);
            }
            Err(error) => self.workspace = Err(error.to_string()),
        }
    }

    fn show_fatal(&mut self, ui: &mut egui::Ui, error: &str) {
        let palette = self.palette();
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default()
            .frame(ui::content_frame(&palette))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ctx.content_rect().height() * 0.18).max(40.0));
                    ui.label(
                        RichText::new("Could not open local data")
                            .size(24.0)
                            .color(palette.text),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Personal Command Center could not access its application-owned database.",
                        )
                        .size(13.0)
                        .color(palette.muted),
                    );
                    ui.add_space(12.0);
                    Frame::new()
                        .fill(palette.card)
                        .stroke(egui::Stroke::new(1.0, palette.border))
                        .corner_radius(egui::CornerRadius::same(12))
                        .inner_margin(egui::Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_max_width(760.0);
                            ui.label(RichText::new(error).size(12.0).color(palette.danger));
                        });
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            "No files outside the application's own data directory were touched. \
                             Check directory permissions and free disk space, then retry.",
                        )
                        .size(12.0)
                        .color(palette.muted),
                    );
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if ui::primary_button(ui, &palette, "Retry").clicked() {
                            self.retry_workspace(&ctx);
                        }
                        if ui::secondary_button(ui, "Quit").clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    });
                });
            });
    }
}

impl eframe::App for PccApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme_if_needed(&ctx);
        if self.force_initial_maximize {
            self.force_initial_maximize = false;
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
            ctx.request_repaint();
        }
        self.ensure_current_date();
        self.tick_toast(&ctx);
        self.poll_background_jobs(&ctx);
        self.poll_data_export(&ctx);
        self.poll_github_backup(&ctx);
        self.poll_update_job(&ctx);
        self.poll_git_job(&ctx);
        self.poll_ai_job(&ctx);
        self.poll_voice_job(&ctx);
        if matches!(
            self.update_state.phase,
            UpdatePhase::Installing | UpdatePhase::RollingBack
        ) && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.toast(
                ToastKind::Info,
                "A version switch is in progress. PCC will close when it is safe.",
            );
        }
        if self.restore_job.is_some() && ctx.input(|input| input.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.toast(
                ToastKind::Info,
                "A database restore is in progress. PCC will close when it is safe.",
            );
        }
        if self.restore_job.is_some() {
            self.show_restore_screen(ui);
            self.tick_config_save(&ctx);
            self.show_toast(&ctx);
            return;
        }
        self.handle_shortcuts(&ctx);

        if let Err(error) = &self.workspace {
            let error = error.clone();
            self.show_fatal(ui, &error);
            self.show_toast(&ctx);
            self.tick_config_save(&ctx);
            return;
        }

        self.ensure_data();
        self.tick_journal_save(&ctx);
        self.check_calendar_reminders(&ctx);
        self.check_reminders(&ctx);
        self.check_github_backup(&ctx);
        let palette = self.palette();

        self.show_sidebar(ui);
        self.show_topbar(ui);
        self.show_config_notice(ui);
        if self.config.ai.panel_open {
            self.show_ai_panel(ui);
        }

        self.render_current_view(ui, &palette);

        self.show_modals(&ctx);
        self.tick_config_save(&ctx);
        self.show_toast(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(recorder) = self.voice.recorder.take() {
            let mut child = recorder.child;
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&recorder.raw_path);
        }
        self.voice.job = None;
        let restore_running = self.restore_job.is_some();
        if let Some(job) = self.restore_job.take()
            && let Some(handle) = job.handle
        {
            let _ = handle.join();
        }
        if !restore_running {
            self.flush_journal_now();
        }
        self.flush_config_now();
        if let Some(job) = self.backup_job.take()
            && let Some(handle) = job.handle
        {
            let _ = handle.join();
        }
        if let Some(job) = self.integrity_job.take()
            && let Some(handle) = job.handle
        {
            let _ = handle.join();
        }
        if let Some(job) = self.data_export_job.take()
            && let Some(handle) = job.handle
        {
            let _ = handle.join();
        }
        if let Some(job) = self.github_backup.job.take()
            && let Some(handle) = job.handle
        {
            let _ = handle.join();
        }
        // Git inspection and AI requests are read-only and may be waiting on an
        // external command or network. Do not delay exit; the process ends them.
        self.projects.git_job = None;
        self.ai_job = None;
    }
}

fn workspace_error(workspace: &std::result::Result<Workspace, String>) -> Option<String> {
    workspace.as_ref().err().cloned()
}
