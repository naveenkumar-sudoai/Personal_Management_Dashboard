//! Shared foundations for Personal Command Center.
//!
//! This crate contains the configuration model, application-owned path
//! resolution, the module/widget registry and the common error type. It must not
//! depend on egui, windowing code or a database driver so that future mobile and
//! background components can reuse it.

#![forbid(unsafe_code)]

mod config;
mod error;
mod modules;
mod paths;

pub use config::{
    Accent, AiConfig, AppConfig, AppearanceConfig, BackupConfig, CONFIG_SCHEMA_VERSION,
    ConfigStore, DashboardConfig, DashboardWidgetPreference, Density, GitHubBackupConfig,
    GitHubBackupSchedule, JournalConfig, ModulePreference, NavigationConfig, ShortcutConfig,
    SoundConfig, StartupConfig, ThemeMode, WindowConfig, default_journal_prompts,
    module_is_available, module_status_label,
};
pub use error::{PccError, Result};
pub use modules::{
    AI_MODULE, CALENDAR_MODULE, DASHBOARD_WIDGETS, DashboardWidgetDefinition, HOME_MODULE,
    INVENTORY_MODULE, JOURNAL_MODULE, KITCHEN_MODULE, MODULES, ModuleDefinition, ModuleStatus,
    PLANNING_MODULE, PROJECTS_MODULE, REMINDERS_MODULE, SETTINGS_MODULE, WELLNESS_MODULE,
    WidgetSize, dashboard_widget, is_known_module, module,
};
pub use paths::AppPaths;
