//! Personal-life domain modules for Personal Command Center.
//!
//! These records are independent of the desktop shell and SQLite. The crate
//! currently provides goals and will grow with calendar, journal, projects,
//! wellness, kitchen and inventory modules as those vertical slices are built.

#![forbid(unsafe_code)]

pub mod calendar;
pub mod goals;
pub mod ids;
pub mod inventory;
pub mod journal;
pub mod kitchen;
pub mod projects;
pub mod reminders;
pub mod wellness;

pub use calendar::{
    CalendarEvent, CalendarEventDraft, CalendarOccurrence, CalendarRecurrence, CalendarRepository,
    CalendarService,
};
pub use goals::{
    Goal, GoalDraft, GoalFilter, GoalHorizon, GoalProgress, GoalRepository, GoalService,
    GoalStatus, GoalStatusFilter, Milestone, MilestoneDraft,
};
pub use ids::{
    CalendarEventId, GoalId, IngredientId, InventoryItemId, JournalEntryId, LabelId,
    MaintenanceRecordId, MealPlanEntryId, MealSlotId, MilestoneId, ProjectId, ProjectMilestoneId,
    ProjectSessionId, RecipeId, RecipeIngredientId, ReminderId, ReminderLogId, RoutineId,
    ShoppingItemId, StockMovementId, SupplementId, SupplementIntakeId, WellnessLogId,
};
pub use inventory::{
    InventoryFilter, InventoryItem, InventoryItemDraft, InventoryKind, InventoryMaintenance,
    InventoryMaintenanceDraft, InventoryRepository, InventoryService,
};
pub use journal::{
    JournalEntry, JournalEntryDraft, JournalFilter, JournalLinkTarget, JournalRepository,
    JournalService, render_markdown,
};
pub use kitchen::{
    Ingredient, IngredientDraft, KitchenRepository, KitchenService, MealPlanEntry, MealSlot,
    Recipe, RecipeDraft, RecipeIngredient, RecipeIngredientDraft, RecipePlan, RecipeRequirement,
    ShoppingItem, StockDeduction, Supplement, SupplementDraft, SupplementIntake,
    SupplementIntakeDraft, convert_unit,
};
pub use projects::{
    PausedProjectTimer, Project, ProjectDraft, ProjectFilter, ProjectMilestone,
    ProjectMilestoneDraft, ProjectRepository, ProjectService, ProjectSession, ProjectStatus,
    ProjectWrapUp,
};
pub use reminders::{
    Reminder, ReminderDraft, ReminderLog, ReminderLogDraft, ReminderRepository, ReminderSchedule,
    ReminderService, weekday_from_label, weekday_name,
};
pub use wellness::{
    Routine, RoutineDraft, RoutineSchedule, WellnessFilter, WellnessLog, WellnessRepository,
    WellnessService,
};
