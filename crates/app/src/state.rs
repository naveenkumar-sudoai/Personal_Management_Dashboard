//! Application state shared by the shell and feature views.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::process::Child;
use std::sync::mpsc::Receiver;
use std::thread::JoinHandle;
use std::time::{Instant, SystemTime};

use chrono::{Datelike, Duration, NaiveDate, Utc};
use pcc_core::{AppPaths, PccError, Result};
use pcc_integrations::{AiCompletionResponse, AiMessage, GitInspection, GithubBackupOutcome};
use pcc_life::{
    CalendarEventId, CalendarOccurrence, CalendarService, Goal, GoalFilter, GoalHorizon, GoalId,
    GoalProgress, GoalService, GoalStatusFilter, Ingredient, InventoryItem, InventoryItemId,
    InventoryKind, InventoryMaintenance, InventoryService, JournalEntry, JournalEntryId,
    JournalLinkTarget, JournalService, KitchenService, MealPlanEntry, MealSlot, PausedProjectTimer,
    Project, ProjectId, ProjectService, ProjectSession, ProjectStatus, ProjectWrapUp, Recipe,
    RecipeId, RecipePlan, Reminder, ReminderLog, ReminderService, Routine, RoutineId, ShoppingItem,
    Supplement, SupplementIntake, WellnessLog, WellnessService,
};
use pcc_storage::{
    Database, SqliteCalendarRepository, SqliteGoalRepository, SqliteInventoryRepository,
    SqliteJournalRepository, SqliteKitchenRepository, SqliteProjectRepository,
    SqliteReminderRepository, SqliteTaskRepository, SqliteWellnessRepository,
};
use pcc_tasks::{
    DueFilter, SavedTaskView, Task, TaskCategory, TaskCategoryId, TaskCounts, TaskFilter, TaskId,
    TaskList, TaskListId, TaskPriority, TaskService, TaskStatusFilter,
};

use crate::ai_tools::PendingAiWrite;

/// Runtime services available once the database has opened successfully.
#[derive(Clone)]
pub(crate) struct Workspace {
    pub(crate) database: Database,
    pub(crate) tasks: TaskService<SqliteTaskRepository>,
    pub(crate) goals: GoalService<SqliteGoalRepository>,
    pub(crate) calendar: CalendarService<SqliteCalendarRepository>,
    pub(crate) journal: JournalService<SqliteJournalRepository>,
    pub(crate) projects: ProjectService<SqliteProjectRepository>,
    pub(crate) wellness: WellnessService<SqliteWellnessRepository>,
    pub(crate) kitchen: KitchenService<SqliteKitchenRepository>,
    pub(crate) inventory: InventoryService<SqliteInventoryRepository>,
    pub(crate) reminders: ReminderService<SqliteReminderRepository>,
}

impl Workspace {
    /// Open the application-owned database and build services.
    pub(crate) fn open(paths: &AppPaths) -> Result<Self> {
        paths.ensure_directories()?;
        let database = Database::open(paths.database_file())?;
        let repository = SqliteTaskRepository::new(database.clone());
        let goal_repository = SqliteGoalRepository::new(database.clone());
        let calendar_repository = SqliteCalendarRepository::new(database.clone());
        let journal_repository = SqliteJournalRepository::new(database.clone());
        let project_repository = SqliteProjectRepository::new(database.clone());
        let wellness_repository = SqliteWellnessRepository::new(database.clone());
        let kitchen_repository = SqliteKitchenRepository::new(database.clone());
        let inventory_repository = SqliteInventoryRepository::new(database.clone());
        let reminder_repository = SqliteReminderRepository::new(database.clone());
        Ok(Self {
            database,
            tasks: TaskService::new(repository),
            goals: GoalService::new(goal_repository),
            calendar: CalendarService::new(calendar_repository),
            journal: JournalService::new(journal_repository),
            projects: ProjectService::new(project_repository),
            wellness: WellnessService::new(wellness_repository),
            kitchen: KitchenService::new(kitchen_repository),
            inventory: InventoryService::new(inventory_repository),
            reminders: ReminderService::new(reminder_repository),
        })
    }
}

/// Cached summary data shared by Home, Planning navigation, and quick capture.
#[derive(Clone, Default)]
pub(crate) struct TaskSummary {
    pub(crate) lists: Vec<TaskList>,
    pub(crate) categories: Vec<TaskCategory>,
    pub(crate) tags: Vec<String>,
    pub(crate) all_tags: Vec<String>,
    pub(crate) counts: TaskCounts,
    pub(crate) today_tasks: Vec<Task>,
    pub(crate) upcoming_tasks: Vec<Task>,
    pub(crate) recent_completed_tasks: Vec<Task>,
    pub(crate) default_list_id: Option<TaskListId>,
}

impl TaskSummary {
    /// Load the current summary from the task service.
    pub(crate) fn load(
        tasks: &TaskService<SqliteTaskRepository>,
        today: NaiveDate,
    ) -> Result<Self> {
        let lists = tasks.lists()?;
        let default_list_id = lists
            .iter()
            .find(|list| list.is_default)
            .map(|list| list.id);
        let categories = tasks.categories()?;
        let tags = tasks.tags()?;
        let all_tags = tasks.all_tags()?;
        let counts = tasks.counts(today)?;
        let today_tasks = tasks.tasks(
            &TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Today,
                limit: Some(6),
                ..TaskFilter::default()
            },
            today,
        )?;
        let upcoming_tasks = tasks.tasks(
            &TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Upcoming,
                limit: Some(5),
                ..TaskFilter::default()
            },
            today,
        )?;
        let recent_completed_tasks = tasks.tasks(
            &TaskFilter {
                status: TaskStatusFilter::Completed,
                limit: Some(5),
                ..TaskFilter::default()
            },
            today,
        )?;
        Ok(Self {
            lists,
            categories,
            tags,
            all_tags,
            counts,
            today_tasks,
            upcoming_tasks,
            recent_completed_tasks,
            default_list_id,
        })
    }
}

/// Which task view is selected in Planning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlanningView {
    AllOpen,
    Today,
    ThisWeek,
    Upcoming,
    Overdue,
    Completed,
    List(TaskListId),
}

impl PlanningView {
    /// Base status and due filters for this view.
    pub(crate) fn base_filter(&self) -> TaskFilter {
        match self {
            Self::AllOpen => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Any,
                ..TaskFilter::default()
            },
            Self::Today => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Today,
                ..TaskFilter::default()
            },
            Self::ThisWeek => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::ThisWeek,
                ..TaskFilter::default()
            },
            Self::Upcoming => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Upcoming,
                ..TaskFilter::default()
            },
            Self::Overdue => TaskFilter {
                status: TaskStatusFilter::Open,
                due: DueFilter::Overdue,
                ..TaskFilter::default()
            },
            Self::Completed => TaskFilter {
                status: TaskStatusFilter::Completed,
                due: DueFilter::Any,
                ..TaskFilter::default()
            },
            Self::List(list_id) => TaskFilter {
                status: TaskStatusFilter::Open,
                list_id: Some(*list_id),
                ..TaskFilter::default()
            },
        }
    }

    /// Human-readable label, resolving custom list names.
    pub(crate) fn label(&self, lists: &[TaskList]) -> String {
        match self {
            Self::AllOpen => "All open".to_owned(),
            Self::Today => "Today".to_owned(),
            Self::ThisWeek => "This week".to_owned(),
            Self::Upcoming => "Upcoming".to_owned(),
            Self::Overdue => "Overdue".to_owned(),
            Self::Completed => "Completed".to_owned(),
            Self::List(id) => lists
                .iter()
                .find(|list| list.id == *id)
                .map(|list| list.name.clone())
                .unwrap_or_else(|| "List".to_owned()),
        }
    }

    /// Optional count shown in the view switcher.
    pub(crate) fn count(&self, counts: &TaskCounts) -> Option<u32> {
        match self {
            Self::AllOpen => Some(counts.open),
            Self::Today => Some(counts.due_today),
            Self::ThisWeek => Some(counts.due_this_week),
            Self::Overdue => Some(counts.overdue),
            Self::Completed => Some(counts.completed),
            Self::Upcoming | Self::List(_) => None,
        }
    }
}

/// Top-level mode inside the Planning module.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PlanningMode {
    /// Task views, filters and lists.
    #[default]
    Tasks,
    /// Goals and milestones.
    Goals,
}

/// Filter state for the task view.
#[derive(Clone, Debug)]
pub(crate) struct PlanningState {
    pub(crate) mode: PlanningMode,
    pub(crate) view: PlanningView,
    pub(crate) search: String,
    pub(crate) category_filter: Option<TaskCategoryId>,
    pub(crate) priority_filter: Option<TaskPriority>,
    pub(crate) tag_filter: Option<String>,
    pub(crate) tasks: Vec<Task>,
    pub(crate) loaded_key: Option<PlanningLoadedKey>,
    pub(crate) saved_views: Vec<SavedTaskView>,
    pub(crate) saved_views_version: Option<u64>,
    pub(crate) bulk_mode: bool,
    pub(crate) bulk_selected: HashSet<TaskId>,
}

impl Default for PlanningState {
    fn default() -> Self {
        Self {
            mode: PlanningMode::Tasks,
            view: PlanningView::AllOpen,
            search: String::new(),
            category_filter: None,
            priority_filter: None,
            tag_filter: None,
            tasks: Vec::new(),
            loaded_key: None,
            saved_views: Vec::new(),
            saved_views_version: None,
            bulk_mode: false,
            bulk_selected: HashSet::new(),
        }
    }
}

impl PlanningState {
    /// Build the effective query from the current view and optional filters.
    pub(crate) fn effective_filter(&self) -> TaskFilter {
        let mut filter = self.view.base_filter();
        filter.search = Some(self.search.clone());
        filter.category_id = self.category_filter;
        filter.priority = self.priority_filter;
        filter.tag = self.tag_filter.clone();
        filter
    }

    /// Whether any optional filter is active.
    pub(crate) fn has_optional_filters(&self) -> bool {
        self.category_filter.is_some()
            || self.priority_filter.is_some()
            || self.tag_filter.is_some()
            || !self.search.trim().is_empty()
    }

    /// Clear search and optional filters, but keep the selected view.
    pub(crate) fn clear_optional_filters(&mut self) {
        self.search.clear();
        self.category_filter = None;
        self.priority_filter = None;
        self.tag_filter = None;
    }

    /// Drop bulk selections that are no longer visible in the current task list.
    pub(crate) fn prune_selection(&mut self) {
        let visible: HashSet<_> = self.tasks.iter().map(|task| task.id).collect();
        self.bulk_selected.retain(|id| visible.contains(id));
    }

    /// Drop filters that refer to records which no longer exist.
    pub(crate) fn prune_filters(&mut self, summary: &TaskSummary) {
        if let PlanningView::List(id) = self.view
            && !summary.lists.iter().any(|list| list.id == id)
        {
            self.view = PlanningView::AllOpen;
        }
        if let Some(category_id) = self.category_filter
            && !summary
                .categories
                .iter()
                .any(|category| category.id == category_id)
        {
            self.category_filter = None;
        }
        if let Some(tag) = self.tag_filter.clone()
            && !summary
                .tags
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(&tag))
        {
            self.tag_filter = None;
        }
    }
}

/// Cache key for the visible task query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlanningLoadedKey {
    pub(crate) data_version: u64,
    pub(crate) view: PlanningView,
    pub(crate) search: String,
    pub(crate) category_filter: Option<TaskCategoryId>,
    pub(crate) priority_filter: Option<TaskPriority>,
    pub(crate) tag_filter: Option<String>,
}

impl PlanningState {
    pub(crate) fn key(&self, data_version: u64) -> PlanningLoadedKey {
        PlanningLoadedKey {
            data_version,
            view: self.view,
            search: self.search.clone(),
            category_filter: self.category_filter,
            priority_filter: self.priority_filter,
            tag_filter: self.tag_filter.clone(),
        }
    }
}

/// Calendar display mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum CalendarViewMode {
    /// Month grid.
    #[default]
    Month,
    /// Seven-day agenda.
    Week,
    /// One-day agenda.
    Day,
}

impl CalendarViewMode {
    /// Human-readable label.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Month => "Month",
            Self::Week => "Week",
            Self::Day => "Day",
        }
    }

    /// Inclusive date range for this mode and anchor date.
    pub(crate) fn range(self, anchor: NaiveDate) -> (NaiveDate, NaiveDate) {
        match self {
            Self::Month => {
                let first =
                    NaiveDate::from_ymd_opt(anchor.year(), anchor.month(), 1).unwrap_or(anchor);
                let start = first - Duration::days(first.weekday().num_days_from_monday() as i64);
                (start, start + Duration::days(41))
            }
            Self::Week => {
                let start = anchor - Duration::days(anchor.weekday().num_days_from_monday() as i64);
                (start, start + Duration::days(6))
            }
            Self::Day => (anchor, anchor),
        }
    }
}

/// Cache key for the visible calendar range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CalendarLoadedKey {
    pub(crate) data_version: u64,
    pub(crate) mode: CalendarViewMode,
    pub(crate) anchor: NaiveDate,
}

/// Cached calendar range data.
#[derive(Clone, Debug)]
pub(crate) struct CalendarState {
    pub(crate) mode: CalendarViewMode,
    pub(crate) anchor: NaiveDate,
    pub(crate) occurrences: Vec<CalendarOccurrence>,
    pub(crate) upcoming: Vec<CalendarOccurrence>,
    pub(crate) tasks: Vec<pcc_tasks::Task>,
    pub(crate) loaded_key: Option<CalendarLoadedKey>,
    pub(crate) reminded: HashSet<(CalendarEventId, NaiveDate)>,
    pub(crate) last_reminder_check: Option<Instant>,
}

impl CalendarState {
    pub(crate) fn new(today: NaiveDate) -> Self {
        Self {
            mode: CalendarViewMode::Month,
            anchor: today,
            occurrences: Vec::new(),
            upcoming: Vec::new(),
            tasks: Vec::new(),
            loaded_key: None,
            reminded: HashSet::new(),
            last_reminder_check: None,
        }
    }

    pub(crate) fn range(&self) -> (NaiveDate, NaiveDate) {
        self.mode.range(self.anchor)
    }

    pub(crate) fn key(&self, data_version: u64) -> CalendarLoadedKey {
        CalendarLoadedKey {
            data_version,
            mode: self.mode,
            anchor: self.anchor,
        }
    }
}

/// Cached goals, filters and derived progress.
#[derive(Clone, Debug)]
pub(crate) struct GoalState {
    pub(crate) goals: Vec<Goal>,
    pub(crate) progress: HashMap<GoalId, GoalProgress>,
    pub(crate) loaded_version: Option<u64>,
    pub(crate) status_filter: GoalStatusFilter,
    pub(crate) horizon_filter: Option<GoalHorizon>,
    pub(crate) search: String,
}

impl Default for GoalState {
    fn default() -> Self {
        Self {
            goals: Vec::new(),
            progress: HashMap::new(),
            loaded_version: None,
            status_filter: GoalStatusFilter::Active,
            horizon_filter: None,
            search: String::new(),
        }
    }
}

impl GoalState {
    /// Human-readable label for the current status filter.
    pub(crate) fn status_filter_label(&self) -> &'static str {
        match self.status_filter {
            GoalStatusFilter::Active => "Active",
            GoalStatusFilter::Completed => "Completed",
            GoalStatusFilter::Archived => "Archived",
            GoalStatusFilter::All => "All goals",
        }
    }

    /// Refresh every goal and its progress while preserving the user's filters.
    pub(crate) fn refresh(
        &mut self,
        goals: &GoalService<SqliteGoalRepository>,
        data_version: u64,
    ) -> Result<()> {
        let loaded = goals.goals(&GoalFilter {
            status: GoalStatusFilter::All,
            horizon: None,
            search: String::new(),
        })?;
        let mut progress = HashMap::new();
        for goal in &loaded {
            progress.insert(goal.id, goals.progress(goal.id)?);
        }
        self.goals = loaded;
        self.progress = progress;
        self.loaded_version = Some(data_version);
        Ok(())
    }

    /// Goals matching the current in-memory filters.
    pub(crate) fn visible(&self) -> Vec<&Goal> {
        let query = self.search.trim().to_lowercase();
        self.goals
            .iter()
            .filter(|goal| {
                let status_matches = match self.status_filter {
                    GoalStatusFilter::Active => goal.status == pcc_life::GoalStatus::Active,
                    GoalStatusFilter::Completed => goal.status == pcc_life::GoalStatus::Completed,
                    GoalStatusFilter::Archived => goal.status == pcc_life::GoalStatus::Archived,
                    GoalStatusFilter::All => true,
                };
                let horizon_matches = self
                    .horizon_filter
                    .is_none_or(|horizon| goal.horizon == horizon);
                let search_matches = query.is_empty()
                    || goal.title.to_lowercase().contains(&query)
                    || goal.description.to_lowercase().contains(&query);
                status_matches && horizon_matches && search_matches
            })
            .collect()
    }
}

/// Daily journal editor and entry-list cache.
#[derive(Clone, Debug)]
pub(crate) struct JournalState {
    pub(crate) entries: Vec<JournalEntry>,
    pub(crate) link_tasks: Vec<Task>,
    pub(crate) entries_version: Option<u64>,
    pub(crate) selected_date: NaiveDate,
    pub(crate) entry_id: Option<JournalEntryId>,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) tags_text: String,
    pub(crate) links: Vec<JournalLinkTarget>,
    pub(crate) initialized: bool,
    pub(crate) dirty: bool,
    pub(crate) last_edit: Option<Instant>,
    pub(crate) last_saved: Option<Instant>,
    pub(crate) error: Option<String>,
    pub(crate) preview: bool,
    pub(crate) search: String,
}

impl JournalState {
    pub(crate) fn new(today: NaiveDate) -> Self {
        Self {
            entries: Vec::new(),
            link_tasks: Vec::new(),
            entries_version: None,
            selected_date: today,
            entry_id: None,
            title: String::new(),
            body: String::new(),
            tags_text: String::new(),
            links: Vec::new(),
            initialized: false,
            dirty: false,
            last_edit: None,
            last_saved: None,
            error: None,
            preview: false,
            search: String::new(),
        }
    }
}

/// Result snapshot of a read-only Git inspection for one project.
#[derive(Clone, Debug)]
pub(crate) struct ProjectGitState {
    pub(crate) project_id: ProjectId,
    pub(crate) loading: bool,
    pub(crate) inspection: Option<GitInspection>,
    pub(crate) error: Option<String>,
}

/// Background read-only Git inspection job.
pub(crate) struct GitJob {
    pub(crate) project_id: ProjectId,
    pub(crate) receiver: Receiver<std::result::Result<GitInspection, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Projects, selected detail, linked tasks, timers and Git inspection state.
pub(crate) struct ProjectState {
    pub(crate) projects: Vec<Project>,
    pub(crate) loaded_version: Option<u64>,
    pub(crate) selected_id: Option<ProjectId>,
    pub(crate) search: String,
    pub(crate) status_filter: Option<ProjectStatus>,
    pub(crate) sessions: Vec<ProjectSession>,
    pub(crate) active_session: Option<ProjectSession>,
    pub(crate) paused_timer: Option<PausedProjectTimer>,
    pub(crate) linked_tasks: Vec<Task>,
    pub(crate) wrapup: Option<ProjectWrapUp>,
    pub(crate) detail_key: Option<(ProjectId, u64)>,
    pub(crate) git: Option<ProjectGitState>,
    pub(crate) git_job: Option<GitJob>,
}

impl ProjectState {
    pub(crate) fn new() -> Self {
        Self {
            projects: Vec::new(),
            loaded_version: None,
            selected_id: None,
            search: String::new(),
            status_filter: None,
            sessions: Vec::new(),
            active_session: None,
            paused_timer: None,
            linked_tasks: Vec::new(),
            wrapup: None,
            detail_key: None,
            git: None,
            git_job: None,
        }
    }
}

/// Wellness routines, today's completion marks and the selected routine's history.
pub(crate) struct WellnessState {
    pub(crate) routines: Vec<Routine>,
    pub(crate) loaded_version: Option<u64>,
    pub(crate) selected_id: Option<RoutineId>,
    pub(crate) search: String,
    pub(crate) include_archived: bool,
    pub(crate) today_logs: Vec<WellnessLog>,
    pub(crate) recent_logs: Vec<WellnessLog>,
    pub(crate) selected_logs: Vec<WellnessLog>,
    pub(crate) detail_key: Option<(RoutineId, u64)>,
}

impl WellnessState {
    pub(crate) fn new() -> Self {
        Self {
            routines: Vec::new(),
            loaded_version: None,
            selected_id: None,
            search: String::new(),
            include_archived: false,
            today_logs: Vec::new(),
            recent_logs: Vec::new(),
            selected_logs: Vec::new(),
            detail_key: None,
        }
    }
}

/// Kitchen sub-view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum KitchenTab {
    /// Pantry ingredients and stock.
    #[default]
    Pantry,
    /// Recipes with scaling and stock checks.
    Recipes,
    /// Weekly meal planner.
    MealPlan,
    /// Shopping list.
    Shopping,
    /// Supplements.
    Supplements,
}

impl KitchenTab {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Pantry => "Pantry",
            Self::Recipes => "Recipes",
            Self::MealPlan => "Meal plan",
            Self::Shopping => "Shopping",
            Self::Supplements => "Supplements",
        }
    }
}

/// Cached kitchen data and the active recipe plan.
pub(crate) struct KitchenState {
    pub(crate) tab: KitchenTab,
    pub(crate) pantry_search: String,
    pub(crate) ingredients: Vec<Ingredient>,
    pub(crate) recipes: Vec<Recipe>,
    pub(crate) supplements: Vec<Supplement>,
    pub(crate) supplement_intakes: Vec<SupplementIntake>,
    pub(crate) shopping: Vec<ShoppingItem>,
    pub(crate) meal_slots: Vec<MealSlot>,
    pub(crate) meal_entries: Vec<MealPlanEntry>,
    pub(crate) today_meal_entries: Vec<MealPlanEntry>,
    pub(crate) loaded_version: Option<u64>,
    pub(crate) meal_week: NaiveDate,
    pub(crate) meal_week_key: Option<(NaiveDate, u64)>,
    pub(crate) selected_recipe: Option<RecipeId>,
    pub(crate) recipe_servings: u32,
    pub(crate) recipe_plan: Option<RecipePlan>,
    pub(crate) plan_key: Option<(RecipeId, u32, u64)>,
    pub(crate) new_shopping_name: String,
    pub(crate) new_shopping_quantity: String,
    pub(crate) new_shopping_unit: String,
}

impl KitchenState {
    pub(crate) fn new(today: NaiveDate) -> Self {
        Self {
            tab: KitchenTab::Pantry,
            pantry_search: String::new(),
            ingredients: Vec::new(),
            recipes: Vec::new(),
            supplements: Vec::new(),
            supplement_intakes: Vec::new(),
            shopping: Vec::new(),
            meal_slots: Vec::new(),
            meal_entries: Vec::new(),
            today_meal_entries: Vec::new(),
            loaded_version: None,
            meal_week: today,
            meal_week_key: None,
            selected_recipe: None,
            recipe_servings: 0,
            recipe_plan: None,
            plan_key: None,
            new_shopping_name: String::new(),
            new_shopping_quantity: String::new(),
            new_shopping_unit: String::new(),
        }
    }
}

/// Inventory list, selected item and maintenance history cache.
pub(crate) struct InventoryState {
    pub(crate) items: Vec<InventoryItem>,
    pub(crate) loaded_version: Option<u64>,
    pub(crate) selected_id: Option<InventoryItemId>,
    pub(crate) search: String,
    pub(crate) kind_filter: Option<InventoryKind>,
    pub(crate) low_stock_only: bool,
    pub(crate) maintenance: Vec<InventoryMaintenance>,
    pub(crate) detail_key: Option<(InventoryItemId, u64)>,
}

impl InventoryState {
    pub(crate) fn new() -> Self {
        Self {
            items: Vec::new(),
            loaded_version: None,
            selected_id: None,
            search: String::new(),
            kind_filter: None,
            low_stock_only: false,
            maintenance: Vec::new(),
            detail_key: None,
        }
    }
}

/// Runtime state for the opt-in GitHub backup worker and keyring token.
#[derive(Default)]
pub(crate) struct GithubBackupState {
    pub(crate) token: Option<String>,
    pub(crate) token_input: String,
    pub(crate) token_in_keyring: bool,
    pub(crate) token_checked: bool,
    pub(crate) job: Option<GithubBackupJob>,
    pub(crate) last_error: Option<String>,
    pub(crate) last_attempt: Option<Instant>,
    pub(crate) last_check: Option<Instant>,
}

/// Background GitHub backup job.
pub(crate) struct GithubBackupJob {
    pub(crate) receiver: Receiver<std::result::Result<GithubBackupOutcome, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Reminder cache and the last notification sweep.
#[derive(Default)]
pub(crate) struct RemindersState {
    pub(crate) reminders: Vec<Reminder>,
    pub(crate) logs: Vec<ReminderLog>,
    pub(crate) loaded_version: Option<u64>,
    pub(crate) last_check: Option<Instant>,
}

/// AI chat messages and session input. Nothing here is persisted.
#[derive(Default)]
pub(crate) struct AiChatState {
    pub(crate) messages: Vec<AiMessage>,
    pub(crate) protocol: Vec<AiMessage>,
    pub(crate) input: String,
    pub(crate) key_input: String,
    pub(crate) busy: bool,
    pub(crate) tool_rounds: u8,
    pub(crate) pending_writes: Vec<PendingAiWrite>,
    pub(crate) error: Option<String>,
}

/// Background explicit AI completion request.
pub(crate) struct AiJob {
    pub(crate) receiver: Receiver<std::result::Result<AiCompletionResponse, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Active microphone recording. The child is `arecord` writing raw PCM.
pub(crate) struct VoiceRecorder {
    pub(crate) child: Child,
    pub(crate) raw_path: PathBuf,
    pub(crate) started: Instant,
}

/// Background DeepSeek speech-to-text request.
pub(crate) struct VoiceJob {
    pub(crate) receiver: Receiver<std::result::Result<String, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Voice recording and transcription state.
#[derive(Default)]
pub(crate) struct VoiceState {
    pub(crate) recorder: Option<VoiceRecorder>,
    pub(crate) job: Option<VoiceJob>,
    pub(crate) error: Option<String>,
}

/// A completed backup reported by a background thread.
#[derive(Clone, Debug)]
pub(crate) struct BackupOutcome {
    pub(crate) path: std::path::PathBuf,
}

/// Background backup job. The thread does not own the UI lock.
pub(crate) struct BackupJob {
    pub(crate) receiver: Receiver<std::result::Result<BackupOutcome, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Background full-data export job.
pub(crate) struct DataExportJob {
    pub(crate) receiver: Receiver<std::result::Result<std::path::PathBuf, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Background integrity-check job.
pub(crate) struct IntegrityJob {
    pub(crate) receiver: Receiver<std::result::Result<pcc_storage::IntegrityReport, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Successful backup-restore result.
#[derive(Clone, Debug)]
pub(crate) struct RestoreOutcome {
    pub(crate) restored_from: std::path::PathBuf,
    pub(crate) safety_backup: std::path::PathBuf,
}

/// Background database-restore job. The worker uses the live database lock, and
/// the app hides all database-backed views until it completes.
pub(crate) struct RestoreJob {
    pub(crate) receiver: Receiver<std::result::Result<RestoreOutcome, String>>,
    pub(crate) handle: Option<JoinHandle<()>>,
}

/// Semantic tone for an operation message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToastKind {
    Success,
    Error,
    Info,
}

/// Transient operation message. Errors remain long enough to read and can be
/// dismissed.
#[derive(Clone, Debug)]
pub(crate) struct Toast {
    pub(crate) kind: ToastKind,
    pub(crate) message: String,
    pub(crate) shown_at: Instant,
    pub(crate) expires_at: Option<Instant>,
}

/// Information about the most recent backup file.
#[derive(Clone, Debug)]
pub(crate) struct BackupFileInfo {
    pub(crate) path: std::path::PathBuf,
    pub(crate) modified: SystemTime,
    pub(crate) bytes: u64,
}

/// Current date and time helpers. Stored timestamps are UTC; display dates use
/// the machine's local timezone.
pub(crate) fn today_local() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// Current UTC timestamp for record changes.
pub(crate) fn now_utc() -> chrono::DateTime<Utc> {
    Utc::now()
}

/// Convert an internal error to a short user-facing string.
pub(crate) fn error_text(error: PccError) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::CalendarViewMode;

    #[test]
    fn calendar_ranges_are_monday_based() {
        let anchor = NaiveDate::from_ymd_opt(2026, 12, 23).expect("date");
        assert_eq!(CalendarViewMode::Day.range(anchor), (anchor, anchor));
        assert_eq!(
            CalendarViewMode::Week.range(anchor),
            (
                NaiveDate::from_ymd_opt(2026, 12, 21).expect("start"),
                NaiveDate::from_ymd_opt(2026, 12, 27).expect("end")
            )
        );
        assert_eq!(
            CalendarViewMode::Month.range(anchor),
            (
                NaiveDate::from_ymd_opt(2026, 11, 30).expect("grid start"),
                NaiveDate::from_ymd_opt(2027, 1, 10).expect("grid end")
            )
        );
    }
}
