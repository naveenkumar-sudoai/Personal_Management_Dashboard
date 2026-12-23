//! The central, read-only registry of application modules and dashboard widgets.
//!
//! The registry intentionally contains presentation metadata (name, icon, order) as
//! well as an honest implementation status. Any screen that lists modules must use
//! this registry so that a new feature only needs to be registered once.

use serde::{Deserialize, Serialize};

/// Stable module identifiers. Use these instead of string literals at call sites.
pub const HOME_MODULE: &str = "home";
/// Planning module containing tasks (and, later, goals).
pub const PLANNING_MODULE: &str = "planning";
/// Independent local calendar module.
pub const CALENDAR_MODULE: &str = "calendar";
/// Recurring reminders, check-ins and completion logs.
pub const REMINDERS_MODULE: &str = "reminders";
/// Exercise, yoga, meditation and routine module.
pub const WELLNESS_MODULE: &str = "wellness";
/// Ingredients, recipes, meal planning and shopping.
pub const KITCHEN_MODULE: &str = "kitchen";
/// Engineering projects, Git activity and time tracking.
pub const PROJECTS_MODULE: &str = "projects";
/// Markdown journal module.
pub const JOURNAL_MODULE: &str = "journal";
/// Personal tools, equipment and electronics components.
pub const INVENTORY_MODULE: &str = "inventory";
/// Optional AI assistant and provider settings.
pub const AI_MODULE: &str = "ai";
/// Application settings.
pub const SETTINGS_MODULE: &str = "settings";

/// Honest implementation status for a module or dashboard widget.
///
/// `Partial` means that some real, tested functionality exists. A feature must
/// never be marked `Available` merely because its screen or data table exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleStatus {
    /// The module's initial feature set is usable and tested.
    Available,
    /// A meaningful subset is usable; the rest is explicitly planned.
    Partial,
    /// No production functionality exists yet.
    Planned,
}

impl ModuleStatus {
    /// Human-readable status label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "Available",
            Self::Partial => "Partially available",
            Self::Planned => "Planned",
        }
    }
}

/// Default width a widget occupies on the home dashboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    /// Half-width card when the window is wide enough.
    Half,
    /// Full-width card.
    Full,
}

impl WidgetSize {
    /// Human-readable label used by the settings screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::Half => "Half width",
            Self::Full => "Full width",
        }
    }
}

/// Metadata for one top-level module.
#[derive(Clone, Copy, Debug)]
pub struct ModuleDefinition {
    /// Stable identifier stored in configuration.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// One-sentence description shown in navigation tooltips and planned pages.
    pub description: &'static str,
    /// A small typographic glyph used in the sidebar.
    pub icon: &'static str,
    /// Whether the module is visible on a fresh installation.
    pub default_visible: bool,
    /// Essential modules (Home, Settings) can never be hidden.
    pub essential: bool,
    /// Honest implementation status.
    pub status: ModuleStatus,
    /// Delivery phase in which the module is/was built.
    pub phase: &'static str,
    /// Short, specific status note for planned or partially implemented modules.
    pub status_detail: &'static str,
}

/// Built-in modules in their default navigation order.
pub const MODULES: &[ModuleDefinition] = &[
    ModuleDefinition {
        id: HOME_MODULE,
        name: "Home",
        description: "Your day at a glance with configurable, data-backed widgets.",
        icon: "⌂",
        default_visible: true,
        essential: true,
        status: ModuleStatus::Available,
        phase: "Phase 1",
        status_detail: "Dashboard widgets are available now.",
    },
    ModuleDefinition {
        id: PLANNING_MODULE,
        name: "Planning",
        description: "Tasks, lists, priorities, deadlines, goals and milestones.",
        icon: "✓",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 2",
        status_detail: "Tasks, lists, categories, priorities, deadlines, goals, milestones and saved custom task views are available.",
    },
    ModuleDefinition {
        id: CALENDAR_MODULE,
        name: "Calendar",
        description: "A local calendar for events, appointments, reminders and due dates.",
        icon: "▦",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 4",
        status_detail: "Events, recurrence, month/week/day views, task due dates and in-app reminders are available.",
    },
    ModuleDefinition {
        id: REMINDERS_MODULE,
        name: "Reminders",
        description: "Recurring check-ins, habit logs and local notifications.",
        icon: "⏰",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 4",
        status_detail: "Recurring reminders with completion logs, in-app notifications and desktop notifications while the app is running are available.",
    },
    ModuleDefinition {
        id: WELLNESS_MODULE,
        name: "Wellness",
        description: "Exercise, yoga, meditation history and custom daily routines.",
        icon: "♡",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 4",
        status_detail: "Custom daily/weekly routines, daily check-ins and completion history are available.",
    },
    ModuleDefinition {
        id: KITCHEN_MODULE,
        name: "Kitchen",
        description: "Indian-cooking-friendly ingredients, recipes, meal plans and shopping.",
        icon: "◉",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 5",
        status_detail: "Pantry stock, unit-aware recipes and scaling, custom meal slots, supplements, shopping lists and confirmed stock deduction are available.",
    },
    ModuleDefinition {
        id: PROJECTS_MODULE,
        name: "Projects",
        description: "Engineering projects, read-only Git activity and focused work sessions.",
        icon: "◈",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 3",
        status_detail: "Projects, milestones, linked tasks, timers, session history, notes and read-only local Git inspection are available. Git and GitHub write/remote actions are intentionally absent.",
    },
    ModuleDefinition {
        id: JOURNAL_MODULE,
        name: "Journal",
        description: "Local Markdown daily entries with prompts, tags and search.",
        icon: "✎",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 2",
        status_detail: "Daily Markdown entries, tags, search, prompts, autosave, export and structured task/goal/project links are available. Optional Obsidian vault linking is not implemented.",
    },
    ModuleDefinition {
        id: INVENTORY_MODULE,
        name: "Inventory",
        description: "Personal tools, equipment, and your own electronics component catalogue.",
        icon: "▣",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Available,
        phase: "Phase 5",
        status_detail: "Tools, equipment and components with quantities, locations, low-stock filters and maintenance history are available.",
    },
    ModuleDefinition {
        id: AI_MODULE,
        name: "AI Assistant",
        description: "An optional assistant that will use explicit application services.",
        icon: "✦",
        default_visible: true,
        essential: false,
        status: ModuleStatus::Partial,
        phase: "Phase 6",
        status_detail: "Explicit chat networking for DeepSeek and OpenAI-compatible endpoints is available with session-only credentials. Application tools and write actions are not implemented.",
    },
    ModuleDefinition {
        id: SETTINGS_MODULE,
        name: "Settings",
        description: "Appearance, navigation, dashboard, backups, startup and integrations.",
        icon: "⚙",
        default_visible: true,
        essential: true,
        status: ModuleStatus::Available,
        phase: "Phase 1",
        status_detail: "Core settings and backup controls are available now.",
    },
];

/// Look up a module's metadata by id.
pub fn module(id: &str) -> Option<&'static ModuleDefinition> {
    MODULES.iter().find(|module| module.id == id)
}

/// Whether a module id is part of the built-in registry.
pub fn is_known_module(id: &str) -> bool {
    module(id).is_some()
}

/// Metadata for one configurable dashboard widget.
#[derive(Clone, Copy, Debug)]
pub struct DashboardWidgetDefinition {
    /// Stable id stored in configuration.
    pub id: &'static str,
    /// Display name.
    pub name: &'static str,
    /// Description used in dashboard settings.
    pub description: &'static str,
    /// A small typographic glyph used in the card header.
    pub icon: &'static str,
    /// Whether a real implementation exists.
    pub available: bool,
    /// Default enabled state for a fresh configuration.
    pub default_enabled: bool,
    /// Default width.
    pub default_size: WidgetSize,
    /// Delivery phase.
    pub phase: &'static str,
}

/// Built-in dashboard widgets in their default order.
///
/// Implemented widgets come first. Planned widgets are registered now so future
/// phases can make them available without redesigning dashboard configuration.
pub const DASHBOARD_WIDGETS: &[DashboardWidgetDefinition] = &[
    DashboardWidgetDefinition {
        id: "quick_capture",
        name: "Quick capture",
        description: "Capture a task into your default list without leaving Home.",
        icon: "✎",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Full,
        phase: "Phase 1",
    },
    DashboardWidgetDefinition {
        id: "today_tasks",
        name: "Today's tasks",
        description: "Open tasks due today, with an overdue count when needed.",
        icon: "◉",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 1",
    },
    DashboardWidgetDefinition {
        id: "upcoming_tasks",
        name: "Upcoming tasks",
        description: "The next dated tasks after today.",
        icon: "→",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 1",
    },
    DashboardWidgetDefinition {
        id: "task_summary",
        name: "Task overview",
        description: "A compact count of open, overdue, due-today and completed tasks.",
        icon: "▤",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Full,
        phase: "Phase 1",
    },
    DashboardWidgetDefinition {
        id: "goal_progress",
        name: "Goal progress",
        description: "Progress towards long-term and short-term goals.",
        icon: "◎",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 2",
    },
    DashboardWidgetDefinition {
        id: "journal_entry",
        name: "Journal entry",
        description: "A shortcut into today's Markdown journal entry.",
        icon: "✎",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 2",
    },
    DashboardWidgetDefinition {
        id: "active_projects",
        name: "Active projects",
        description: "Projects currently in progress and their latest activity.",
        icon: "◈",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 3",
    },
    DashboardWidgetDefinition {
        id: "active_timer",
        name: "Active project timer",
        description: "The running work session, if one exists.",
        icon: "◷",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 3",
    },
    DashboardWidgetDefinition {
        id: "upcoming_events",
        name: "Upcoming events",
        description: "Appointments and events from the local calendar.",
        icon: "▦",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 4",
    },
    DashboardWidgetDefinition {
        id: "daily_routines",
        name: "Daily routines",
        description: "Today's personal routine checklist.",
        icon: "☰",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 4",
    },
    DashboardWidgetDefinition {
        id: "wellness_ritual",
        name: "Wellness rhythm",
        description: "A seven-day completion rhythm across your routines.",
        icon: "♡",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 4",
    },
    DashboardWidgetDefinition {
        id: "meal_plan",
        name: "Meal plan",
        description: "Meals planned for today.",
        icon: "◉",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 5",
    },
    DashboardWidgetDefinition {
        id: "stock_alerts",
        name: "Ingredient stock alerts",
        description: "Ingredients at or below their low-stock threshold.",
        icon: "!",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Half,
        phase: "Phase 5",
    },
    DashboardWidgetDefinition {
        id: "recent_activity",
        name: "Recent activity",
        description: "A local activity feed across goals, journal, projects, kitchen, inventory and completed tasks.",
        icon: "≡",
        available: true,
        default_enabled: true,
        default_size: WidgetSize::Full,
        phase: "Phase 6",
    },
];

/// Look up dashboard widget metadata by id.
pub fn dashboard_widget(id: &str) -> Option<&'static DashboardWidgetDefinition> {
    DASHBOARD_WIDGETS.iter().find(|widget| widget.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn essential_modules_are_visible_by_default() {
        for module in MODULES.iter().filter(|module| module.essential) {
            assert!(module.default_visible, "{} must start visible", module.id);
        }
    }

    #[test]
    fn widget_ids_are_unique() {
        let mut ids: Vec<&str> = DASHBOARD_WIDGETS.iter().map(|widget| widget.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before, "dashboard widget ids must be unique");
    }

    #[test]
    fn planned_widgets_are_disabled_by_default() {
        for widget in DASHBOARD_WIDGETS {
            if !widget.available {
                assert!(
                    !widget.default_enabled,
                    "planned widget {} must not be enabled by default",
                    widget.id
                );
            }
        }
    }

    #[test]
    fn module_ids_are_unique() {
        let mut ids: Vec<&str> = MODULES.iter().map(|module| module.id).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), before, "module ids must be unique");
    }
}
