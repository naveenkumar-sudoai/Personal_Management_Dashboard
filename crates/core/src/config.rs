//! Serializable application settings and their safe, atomic TOML store.
//!
//! User preferences live in TOML. API keys are deliberately absent from this
//! model: future AI credentials must use an OS credential store or a
//! session-only value, never this file, logs or source code.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{PccError, Result};
use crate::modules::{
    DASHBOARD_WIDGETS, HOME_MODULE, MODULES, ModuleStatus, WidgetSize, dashboard_widget, module,
};

/// Highest configuration schema understood by this build.
pub const CONFIG_SCHEMA_VERSION: u32 = 7;

/// Widgets that became available after schema 1. Enabling them once on upgrade
/// gives existing users the new capabilities without touching their order or size.
const NEW_WIDGETS_IN_SCHEMA_2: [&str; 8] = [
    "goal_progress",
    "journal_entry",
    "active_projects",
    "active_timer",
    "upcoming_events",
    "daily_routines",
    "meal_plan",
    "stock_alerts",
];

/// Widgets that became available after schema 3. Enabling them once on upgrade
/// exposes the new Home capabilities without overriding later user choices.
const NEW_WIDGETS_IN_SCHEMA_4: [&str; 2] = ["wellness_ritual", "recent_activity"];

/// Theme preference. Dark is the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    /// Dark theme (default).
    Dark,
    /// Light theme.
    Light,
}

impl ThemeMode {
    /// Label for settings controls.
    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

/// Accent color choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    /// Warm teal (default).
    Teal,
    /// Blue.
    Blue,
    /// Violet.
    Violet,
    /// Amber.
    Amber,
    /// Rose.
    Rose,
}

impl Accent {
    /// Label for settings controls.
    pub fn label(self) -> &'static str {
        match self {
            Self::Teal => "Teal",
            Self::Blue => "Blue",
            Self::Violet => "Violet",
            Self::Amber => "Amber",
            Self::Rose => "Rose",
        }
    }

    /// All choices in display order.
    pub const ALL: [Self; 5] = [
        Self::Teal,
        Self::Blue,
        Self::Violet,
        Self::Amber,
        Self::Rose,
    ];
}

/// Layout density.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    /// More breathing room.
    Comfortable,
    /// Tighter spacing for smaller displays.
    Compact,
}

impl Density {
    /// Label for settings controls.
    pub fn label(self) -> &'static str {
        match self {
            Self::Comfortable => "Comfortable",
            Self::Compact => "Compact",
        }
    }
}

/// Appearance preferences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceConfig {
    /// Active theme.
    pub theme: ThemeMode,
    /// Accent color used for selection and primary actions.
    pub accent: Accent,
    /// Vertical spacing density.
    pub density: Density,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            accent: Accent::Teal,
            density: Density::Comfortable,
        }
    }
}

/// Initial window preferences.
///
/// Actual position, size and maximized state are restored by eframe's
/// persistence after the first run. These values seed the window before any
/// geometry has been saved, and `start_maximized` provides the required
/// maximized first launch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowConfig {
    /// Initial window width in logical points.
    pub width: f32,
    /// Initial window height in logical points.
    pub height: f32,
    /// Start maximized when no stored window geometry exists.
    pub start_maximized: bool,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            width: 1440.0,
            height: 900.0,
            start_maximized: true,
        }
    }
}

impl WindowConfig {
    fn normalize(&mut self) {
        if !self.width.is_finite() {
            self.width = Self::default().width;
        }
        if !self.height.is_finite() {
            self.height = Self::default().height;
        }
        self.width = self.width.clamp(960.0, 5120.0);
        self.height = self.height.clamp(640.0, 2880.0);
    }
}

/// Per-module visibility preference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModulePreference {
    /// Module id from the registry.
    pub id: String,
    /// Whether the module appears in the sidebar.
    pub visible: bool,
}

/// Navigation configuration. Order is the vector order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NavigationConfig {
    /// Module visibility and order.
    pub modules: Vec<ModulePreference>,
    /// Last visited module, restored at launch.
    pub last_module: String,
}

impl Default for NavigationConfig {
    fn default() -> Self {
        Self::from_registry()
    }
}

impl NavigationConfig {
    /// Build the default navigation from the module registry.
    pub fn from_registry() -> Self {
        Self {
            modules: MODULES
                .iter()
                .map(|definition| ModulePreference {
                    id: definition.id.to_owned(),
                    visible: definition.default_visible,
                })
                .collect(),
            last_module: HOME_MODULE.to_owned(),
        }
    }

    fn normalize(&mut self) {
        let mut seen = HashSet::new();
        self.modules
            .retain(|preference| seen.insert(preference.id.clone()));

        // Preserve unknown ids for forward compatibility, but always register every
        // built-in module at least once.
        for definition in MODULES {
            if !seen.contains(definition.id) {
                self.modules.push(ModulePreference {
                    id: definition.id.to_owned(),
                    visible: definition.default_visible,
                });
            }
        }

        for preference in &mut self.modules {
            if let Some(definition) = module(&preference.id)
                && definition.essential
            {
                preference.visible = true;
            }
        }

        let last_is_known = module(&self.last_module).is_some();
        let last_visible = self
            .modules
            .iter()
            .find(|preference| preference.id == self.last_module)
            .is_some_and(|preference| preference.visible);
        if !last_is_known || !last_visible {
            self.last_module = HOME_MODULE.to_owned();
        }
    }
}

/// Per-widget placement preference.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardWidgetPreference {
    /// Widget id from the registry.
    pub id: String,
    /// Whether the widget is shown on Home.
    pub enabled: bool,
    /// Requested width.
    pub size: WidgetSize,
}

/// Home dashboard configuration. Order is the vector order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DashboardConfig {
    /// Widgets in display order.
    pub widgets: Vec<DashboardWidgetPreference>,
}

impl Default for DashboardConfig {
    fn default() -> Self {
        Self::from_registry()
    }
}

impl DashboardConfig {
    /// Build the default dashboard from the widget registry.
    pub fn from_registry() -> Self {
        Self {
            widgets: DASHBOARD_WIDGETS
                .iter()
                .map(|definition| DashboardWidgetPreference {
                    id: definition.id.to_owned(),
                    enabled: definition.default_enabled,
                    size: definition.default_size,
                })
                .collect(),
        }
    }

    fn normalize(&mut self) {
        let mut seen = HashSet::new();
        self.widgets
            .retain(|preference| seen.insert(preference.id.clone()));

        for definition in DASHBOARD_WIDGETS {
            if !seen.contains(definition.id) {
                self.widgets.push(DashboardWidgetPreference {
                    id: definition.id.to_owned(),
                    enabled: definition.default_enabled,
                    size: definition.default_size,
                });
            }
        }

        for preference in &mut self.widgets {
            if let Some(definition) = dashboard_widget(&preference.id)
                && !definition.available
            {
                // A planned widget cannot be silently enabled. Keeping the false
                // value is honest and makes the later availability transition
                // explicit.
                preference.enabled = false;
            }
        }
    }
}

/// AI provider preferences. No credential is stored here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    /// Whether the assistant side panel is open.
    pub panel_open: bool,
    /// Provider id (for example `deepseek` or `openai_compatible`).
    pub provider: String,
    /// Provider endpoint. Defaults to DeepSeek's public endpoint for future use.
    pub endpoint: String,
    /// Model id.
    pub model: String,
    /// Reserved for the future network implementation. This build never sends
    /// automatic AI requests, even if this is true.
    pub external_requests_enabled: bool,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            panel_open: false,
            provider: "deepseek".to_owned(),
            endpoint: "https://api.deepseek.com".to_owned(),
            model: "deepseek-chat".to_owned(),
            external_requests_enabled: false,
        }
    }
}

impl AiConfig {
    fn normalize(&mut self) {
        if self.provider.trim().is_empty() {
            self.provider = Self::default().provider;
        }
        if self.endpoint.trim().is_empty() {
            self.endpoint = Self::default().endpoint;
        }
        if self.model.trim().is_empty() {
            self.model = Self::default().model;
        }
        // Networked providers are not implemented in Phase 1. Never leave a
        // persisted flag implying that background requests are active.
        self.external_requests_enabled = false;
    }
}

/// Automatic local backup preferences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupConfig {
    /// Create a backup at most once per interval during startup.
    pub auto_backup: bool,
    /// Minimum hours between automatic backups.
    pub interval_hours: u32,
}

impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            auto_backup: true,
            interval_hours: 24,
        }
    }
}

impl BackupConfig {
    fn normalize(&mut self) {
        self.interval_hours = self.interval_hours.clamp(1, 24 * 30);
    }
}

/// Journal prompt preferences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct JournalConfig {
    /// End-of-day prompts shown in the journal editor and preserved in TOML.
    pub prompts: Vec<String>,
    /// Optional absolute path to an Obsidian vault.
    pub obsidian_vault: String,
    /// Relative folder inside that vault for exported daily notes.
    pub obsidian_folder: String,
}

impl Default for JournalConfig {
    fn default() -> Self {
        Self {
            prompts: default_journal_prompts(),
            obsidian_vault: String::new(),
            obsidian_folder: "PCC Journal".to_owned(),
        }
    }
}

impl JournalConfig {
    /// Trim the vault path and folder, and restore the default folder.
    pub fn normalize(&mut self) {
        self.obsidian_vault = self.obsidian_vault.trim().to_owned();
        self.obsidian_folder = self.obsidian_folder.trim().to_owned();
        if self.obsidian_folder.is_empty() {
            self.obsidian_folder = "PCC Journal".to_owned();
        }
    }
}

/// Default reflective prompts.
pub fn default_journal_prompts() -> Vec<String> {
    [
        "What did I accomplish today?",
        "What did I learn?",
        "What problems did I encounter?",
        "What should I do tomorrow?",
        "Additional notes",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

/// Explicit opt-in launch-at-login setting. Disabled by default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StartupConfig {
    /// Whether the user has enabled the application-owned XDG autostart entry.
    pub launch_at_login: bool,
}

/// User-customisable global keyboard shortcuts.
///
/// Values are textual bindings such as `"Ctrl+Shift+N"`. The desktop parses
/// them; malformed values fall back to defaults there. This type is kept in
/// `pcc-core` so it stays free of egui and can be reused by another client.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShortcutConfig {
    /// Toggle global search.
    pub search: String,
    /// Open the new-task editor.
    pub new_task: String,
    /// Toggle the AI assistant panel.
    pub ai_panel: String,
    /// Open Settings.
    pub settings: String,
    /// Bindings for the first nine visible modules, in sidebar order.
    pub modules: Vec<String>,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        Self {
            search: "Ctrl+K".to_owned(),
            new_task: "Ctrl+Shift+N".to_owned(),
            ai_panel: "Ctrl+J".to_owned(),
            settings: "Ctrl+Comma".to_owned(),
            modules: (1..=9).map(|number| format!("Ctrl+{number}")).collect(),
        }
    }
}

impl ShortcutConfig {
    /// Fill empty bindings and normalise the module list to exactly nine entries.
    pub fn normalize(&mut self) {
        let defaults = Self::default();
        for (value, fallback) in [
            (&mut self.search, defaults.search.as_str()),
            (&mut self.new_task, defaults.new_task.as_str()),
            (&mut self.ai_panel, defaults.ai_panel.as_str()),
            (&mut self.settings, defaults.settings.as_str()),
        ] {
            let trimmed = value.trim().to_owned();
            *value = if trimmed.is_empty() {
                fallback.to_owned()
            } else {
                trimmed
            };
        }
        self.modules = self
            .modules
            .iter()
            .take(9)
            .map(|binding| {
                let trimmed = binding.trim();
                if trimmed.is_empty() {
                    String::new()
                } else {
                    trimmed.to_owned()
                }
            })
            .collect();
        for (index, fallback) in defaults.modules.into_iter().enumerate() {
            if self.modules.len() <= index {
                self.modules.push(fallback);
            } else if self.modules[index].is_empty() {
                self.modules[index] = fallback;
            }
        }
    }
}

/// Sound-effect preferences.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundConfig {
    /// Play short synthesized effects on milestones and failures.
    pub enabled: bool,
    /// Playback volume, 0–100. The WAV is synthesized at this gain.
    pub volume: u8,
}

impl Default for SoundConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 55,
        }
    }
}

impl SoundConfig {
    fn normalize(&mut self) {
        self.volume = self.volume.min(100);
    }
}

/// When the optional GitHub backup runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GitHubBackupSchedule {
    /// Only explicit "Back up now" actions.
    #[default]
    Manual,
    /// Every hour, anchored to the last successful backup.
    Hourly,
    /// Once a day at the configured local time.
    Daily,
    /// Once a week on the configured weekday and local time.
    Weekly,
}

impl GitHubBackupSchedule {
    /// Human label for settings.
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => "Manual only",
            Self::Hourly => "Hourly",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
        }
    }

    /// Every choice in display order.
    pub const ALL: [Self; 4] = [Self::Manual, Self::Hourly, Self::Daily, Self::Weekly];
}

/// Optional off-site copy of the full local export to the user's own GitHub repo.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitHubBackupConfig {
    /// Run the scheduled backup while PCC is open.
    pub enabled: bool,
    /// `owner/repo` or a GitHub repository URL.
    pub repository: String,
    /// Target branch; created when absent.
    pub branch: String,
    /// Schedule while the app is open.
    pub schedule: GitHubBackupSchedule,
    /// Local time of day for daily/weekly backups, minutes after midnight.
    pub time_minute: u16,
    /// Monday=0 … Sunday=6 for weekly backups.
    pub weekday: u8,
    /// Last successful backup, RFC3339 UTC; empty when never.
    pub last_success_at: String,
    /// Last backup commit SHA, for the Settings link.
    pub last_commit_sha: String,
}

impl Default for GitHubBackupConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            repository: String::new(),
            branch: "main".to_owned(),
            schedule: GitHubBackupSchedule::Manual,
            time_minute: 21 * 60,
            weekday: 0,
            last_success_at: String::new(),
            last_commit_sha: String::new(),
        }
    }
}

impl GitHubBackupConfig {
    fn normalize(&mut self) {
        self.repository = self.repository.trim().to_owned();
        self.branch = self.branch.trim().to_owned();
        if self.branch.is_empty() {
            self.branch = "main".to_owned();
        }
        self.time_minute = self.time_minute.min(1439);
        self.weekday = self.weekday.min(6);
        self.last_success_at = self.last_success_at.trim().to_owned();
        self.last_commit_sha = self.last_commit_sha.trim().to_owned();
    }
}

/// Complete user configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Version of this configuration schema.
    pub schema_version: u32,
    /// Theme, accent and density.
    pub appearance: AppearanceConfig,
    /// Seed window dimensions.
    pub window: WindowConfig,
    /// Module visibility and order.
    pub navigation: NavigationConfig,
    /// Dashboard widget placement.
    pub dashboard: DashboardConfig,
    /// AI provider preferences (no secrets).
    pub ai: AiConfig,
    /// Backup preferences.
    pub backup: BackupConfig,
    /// Startup preference.
    pub startup: StartupConfig,
    /// Journal prompt preferences.
    pub journal: JournalConfig,
    /// Global keyboard shortcut bindings.
    pub shortcuts: ShortcutConfig,
    /// Optional synthesized sound effects.
    pub sounds: SoundConfig,
    /// Optional GitHub backup settings (token lives in the OS keyring).
    pub github_backup: GitHubBackupConfig,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: CONFIG_SCHEMA_VERSION,
            appearance: AppearanceConfig::default(),
            window: WindowConfig::default(),
            navigation: NavigationConfig::from_registry(),
            dashboard: DashboardConfig::from_registry(),
            ai: AiConfig::default(),
            backup: BackupConfig::default(),
            startup: StartupConfig::default(),
            journal: JournalConfig::default(),
            shortcuts: ShortcutConfig::default(),
            sounds: SoundConfig::default(),
            github_backup: GitHubBackupConfig::default(),
        }
    }
}

impl AppConfig {
    /// Repair structural invariants after loading or before saving.
    ///
    /// This is intentionally idempotent. It preserves unknown module/widget ids
    /// but enforces that all built-in entries exist, essential modules are
    /// visible, and unavailable widgets remain disabled.
    pub fn normalize(&mut self) {
        let previous_schema = self.schema_version;
        if previous_schema < 2 {
            for widget in &mut self.dashboard.widgets {
                if NEW_WIDGETS_IN_SCHEMA_2.contains(&widget.id.as_str()) {
                    widget.enabled = true;
                }
            }
        }
        if previous_schema < 4 {
            for widget in &mut self.dashboard.widgets {
                if NEW_WIDGETS_IN_SCHEMA_4.contains(&widget.id.as_str()) {
                    widget.enabled = true;
                }
            }
        }
        if self.schema_version < CONFIG_SCHEMA_VERSION {
            self.schema_version = CONFIG_SCHEMA_VERSION;
        }
        self.window.normalize();
        self.navigation.normalize();
        self.dashboard.normalize();
        self.ai.normalize();
        self.backup.normalize();
        self.shortcuts.normalize();
        self.journal.normalize();
        self.sounds.normalize();
        self.github_backup.normalize();
    }

    /// Determine whether a module is currently visible.
    pub fn module_visible(&self, module_id: &str) -> bool {
        if let Some(definition) = module(module_id)
            && definition.essential
        {
            return true;
        }
        self.navigation
            .modules
            .iter()
            .find(|preference| preference.id == module_id)
            .is_some_and(|preference| preference.visible)
    }

    /// Return enabled, implemented widgets in configured order.
    pub fn enabled_available_widgets(&self) -> Vec<&DashboardWidgetPreference> {
        self.dashboard
            .widgets
            .iter()
            .filter(|preference| preference.enabled)
            .filter(|preference| {
                dashboard_widget(&preference.id).is_some_and(|definition| definition.available)
            })
            .collect()
    }
}

/// File-backed TOML configuration store.
#[derive(Clone, Debug)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    /// Create a store for an explicit path.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Path of the backing file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the configuration. Returns `Ok(None)` when no file exists yet.
    ///
    /// A malformed or newer-schema file is returned as an error and is never
    /// overwritten by this method. The caller should start with defaults and
    /// disable saves rather than silently destroying the user's file.
    pub fn load(&self) -> Result<Option<AppConfig>> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(PccError::io(
                    "read configuration",
                    self.path.display(),
                    error,
                ));
            }
        };

        let mut config: AppConfig = toml::from_str(&text).map_err(|error| {
            PccError::config(format!("Could not parse {}: {error}", self.path.display()))
        })?;

        if config.schema_version > CONFIG_SCHEMA_VERSION {
            return Err(PccError::config(format!(
                "{} uses configuration schema {} but this build understands at most {}. \
                 Update Personal Command Center or use a different PCC_CONFIG_DIR.",
                self.path.display(),
                config.schema_version,
                CONFIG_SCHEMA_VERSION
            )));
        }

        config.normalize();
        Ok(Some(config))
    }

    /// Atomically save configuration as pretty TOML.
    pub fn save(&self, config: &AppConfig) -> Result<()> {
        let parent = self.path.parent().ok_or_else(|| {
            PccError::config(format!(
                "Configuration path {} has no parent directory",
                self.path.display()
            ))
        })?;
        fs::create_dir_all(parent)
            .map_err(|error| PccError::io("create directory", parent.display(), error))?;

        let text = toml::to_string_pretty(config)
            .map_err(|error| PccError::config(format!("Could not serialize settings: {error}")))?;

        let temporary = self.path.with_extension("toml.tmp");
        let mut file = File::create(&temporary).map_err(|error| {
            PccError::io("create temporary configuration", temporary.display(), error)
        })?;
        set_owner_only(&file, &temporary)?;
        file.write_all(text.as_bytes()).map_err(|error| {
            PccError::io("write temporary configuration", temporary.display(), error)
        })?;
        file.write_all(b"\n").map_err(|error| {
            PccError::io("write temporary configuration", temporary.display(), error)
        })?;
        file.sync_all().map_err(|error| {
            PccError::io("flush temporary configuration", temporary.display(), error)
        })?;

        if let Err(error) = fs::rename(&temporary, &self.path) {
            let _ = fs::remove_file(&temporary);
            return Err(PccError::io(
                "replace configuration",
                self.path.display(),
                error,
            ));
        }
        Ok(())
    }
}

#[cfg(unix)]
fn set_owner_only(file: &File, path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|error| PccError::io("secure configuration file", path.display(), error))
}

#[cfg(not(unix))]
fn set_owner_only(_file: &File, _path: &Path) -> Result<()> {
    Ok(())
}

/// Module status helper used by settings to show truthful availability.
pub fn module_status_label(module_id: &str) -> Option<&'static str> {
    module(module_id).map(|definition| definition.status.label())
}

/// Whether a module is fully available. Used by callers that want to avoid
/// presenting planned features as operational.
pub fn module_is_available(module_id: &str) -> bool {
    module(module_id).is_some_and(|definition| definition.status == ModuleStatus::Available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use crate::modules::PLANNING_MODULE;

    fn test_directory(name: &str) -> PathBuf {
        let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-tmp")
            .join(format!("{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).expect("create test directory");
        directory
    }

    #[test]
    fn defaults_contain_every_registered_module_and_widget() {
        let config = AppConfig::default();
        assert_eq!(config.navigation.modules.len(), MODULES.len());
        assert_eq!(config.dashboard.widgets.len(), DASHBOARD_WIDGETS.len());
        assert!(config.module_visible(HOME_MODULE));
        assert!(!config.ai.external_requests_enabled);
        assert!(!config.startup.launch_at_login);
    }

    #[test]
    fn normalize_adds_missing_modules_and_forces_essentials_visible() {
        let mut config = AppConfig::default();
        config
            .navigation
            .modules
            .retain(|module| module.id == PLANNING_MODULE);
        config.navigation.modules[0].visible = false;
        config.navigation.last_module = PLANNING_MODULE.to_owned();

        config.normalize();

        assert!(config.navigation.last_module == HOME_MODULE);
        assert_eq!(config.navigation.modules.len(), MODULES.len());
        assert!(config.module_visible(HOME_MODULE));
        assert!(config.module_visible("settings"));
        let planning = config
            .navigation
            .modules
            .iter()
            .find(|module| module.id == PLANNING_MODULE)
            .expect("planning module");
        assert!(!planning.visible);
    }

    #[test]
    fn unknown_configuration_entries_are_preserved() {
        let mut config = AppConfig::default();
        config.navigation.modules.push(ModulePreference {
            id: "future-module".to_owned(),
            visible: true,
        });
        config.dashboard.widgets.push(DashboardWidgetPreference {
            id: "future-widget".to_owned(),
            enabled: true,
            size: WidgetSize::Half,
        });

        config.normalize();

        assert_eq!(
            config
                .navigation
                .modules
                .iter()
                .filter(|module| module.id == "future-module")
                .count(),
            1
        );
        assert_eq!(
            config
                .dashboard
                .widgets
                .iter()
                .filter(|widget| widget.id == "future-widget")
                .count(),
            1
        );
    }

    #[test]
    fn unknown_widgets_are_ignored_by_the_home_renderer() {
        let mut config = AppConfig::default();
        config.dashboard.widgets.push(DashboardWidgetPreference {
            id: "future_widget".to_owned(),
            enabled: true,
            size: WidgetSize::Half,
        });
        config.normalize();
        assert!(
            !config
                .enabled_available_widgets()
                .iter()
                .any(|widget| widget.id == "future_widget")
        );
    }

    #[test]
    fn schema_one_upgrade_enables_newly_available_widgets() {
        let mut config = AppConfig {
            schema_version: 1,
            ..AppConfig::default()
        };
        for widget in &mut config.dashboard.widgets {
            if NEW_WIDGETS_IN_SCHEMA_2.contains(&widget.id.as_str()) {
                widget.enabled = false;
            }
        }
        config.normalize();
        assert_eq!(config.schema_version, CONFIG_SCHEMA_VERSION);
        for id in NEW_WIDGETS_IN_SCHEMA_2 {
            assert!(
                config
                    .dashboard
                    .widgets
                    .iter()
                    .find(|widget| widget.id == id)
                    .is_some_and(|widget| widget.enabled),
                "expected {id} to be enabled after the schema-one upgrade"
            );
        }
    }

    #[test]
    fn schema_three_upgrade_enables_new_home_widgets() {
        let mut config = AppConfig {
            schema_version: 3,
            ..AppConfig::default()
        };
        for widget in &mut config.dashboard.widgets {
            if NEW_WIDGETS_IN_SCHEMA_4.contains(&widget.id.as_str()) {
                widget.enabled = false;
            }
        }
        config.normalize();
        assert_eq!(config.schema_version, CONFIG_SCHEMA_VERSION);
        for id in NEW_WIDGETS_IN_SCHEMA_4 {
            assert!(
                config
                    .dashboard
                    .widgets
                    .iter()
                    .find(|widget| widget.id == id)
                    .is_some_and(|widget| widget.enabled),
                "expected {id} to be enabled after the schema-three upgrade"
            );
        }
    }

    #[test]
    fn schema_six_upgrade_adds_github_backup_defaults() {
        let directory = test_directory("config-schema-six");
        let store = ConfigStore::new(directory.join("config.toml"));
        fs::write(store.path(), "schema_version = 6\n").expect("write schema-6 config");
        let config = store.load().expect("load").expect("config");
        assert_eq!(config.schema_version, CONFIG_SCHEMA_VERSION);
        assert!(!config.github_backup.enabled);
        assert_eq!(config.github_backup.branch, "main");
        assert_eq!(config.github_backup.schedule, GitHubBackupSchedule::Manual);
        assert_eq!(config.github_backup.time_minute, 21 * 60);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn schema_five_upgrade_adds_sound_effect_defaults() {
        let directory = test_directory("config-schema-five");
        let store = ConfigStore::new(directory.join("config.toml"));
        fs::write(store.path(), "schema_version = 5\n").expect("write schema-5 config");
        let config = store.load().expect("load").expect("config");
        assert_eq!(config.schema_version, CONFIG_SCHEMA_VERSION);
        assert!(config.sounds.enabled);
        assert_eq!(config.sounds.volume, 55);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn schema_four_upgrade_adds_obsidian_defaults() {
        let mut config = AppConfig {
            schema_version: 4,
            ..AppConfig::default()
        };
        config.journal.obsidian_vault = " /tmp/vault ".to_owned();
        config.journal.obsidian_folder = "   ".to_owned();
        config.normalize();
        assert_eq!(config.schema_version, CONFIG_SCHEMA_VERSION);
        assert_eq!(config.journal.obsidian_vault, "/tmp/vault");
        assert_eq!(config.journal.obsidian_folder, "PCC Journal");
    }

    #[test]
    fn schema_two_upgrade_adds_default_shortcuts() {
        let mut config = AppConfig {
            schema_version: 2,
            ..AppConfig::default()
        };
        config.shortcuts.modules.clear();
        config.normalize();
        assert_eq!(config.schema_version, CONFIG_SCHEMA_VERSION);
        assert_eq!(config.shortcuts.search, ShortcutConfig::default().search);
        assert_eq!(config.shortcuts.modules.len(), 9);
        assert_eq!(config.shortcuts.modules[0], "Ctrl+1");
    }

    #[test]
    fn round_trip_and_corruption_protection() {
        let directory = test_directory("config-roundtrip");
        let path = directory.join("config.toml");
        let store = ConfigStore::new(&path);

        assert!(store.load().expect("empty load").is_none());

        let mut config = AppConfig::default();
        config.appearance.accent = Accent::Blue;
        config.navigation.last_module = PLANNING_MODULE.to_owned();
        store.save(&config).expect("save");
        assert_eq!(store.load().expect("reload").expect("config"), config);

        fs::write(&path, "this is not = [valid toml\n").expect("write corrupt config");
        let corrupt = fs::read_to_string(&path).expect("read corrupt config");
        let error = store.load().expect_err("corrupt config must fail");
        assert!(matches!(error, PccError::Config(_)));
        assert_eq!(
            fs::read_to_string(&path).expect("read corrupt config again"),
            corrupt,
            "loading must never rewrite a malformed file"
        );

        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn newer_schema_is_rejected() {
        let directory = test_directory("config-schema");
        let path = directory.join("config.toml");
        let store = ConfigStore::new(&path);
        fs::write(
            &path,
            format!("schema_version = {}\n", CONFIG_SCHEMA_VERSION + 1),
        )
        .expect("write config");
        let error = store.load().expect_err("newer schema must fail");
        assert!(matches!(error, PccError::Config(_)));
        let _ = fs::remove_dir_all(directory);
    }
}
