//! Personal-life domain modules for Personal Command Center.
//!
//! These records are independent of the desktop shell and SQLite. The crate
//! currently provides goals and will grow with calendar, journal, projects,
//! wellness, kitchen and inventory modules as those vertical slices are built.

#![forbid(unsafe_code)]

pub mod calendar;
pub mod goals;
pub mod ids;
pub mod journal;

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
    MealPlanEntryId, MilestoneId, ProjectId, ProjectSessionId, RecipeId, RoutineId, ShoppingItemId,
    StockMovementId, WellnessLogId,
};
pub use journal::{
    JournalEntry, JournalEntryDraft, JournalFilter, JournalLinkTarget, JournalRepository,
    JournalService, render_markdown,
};
