//! Personal Command Center desktop entry point.

mod actions;
mod ai_actions;
mod ai_control;
mod ai_tools;
mod app;
mod background;
mod backup;
mod calendar_actions;
mod calendar_editor;
mod confirm;
mod data_export;
mod dialogs;
mod formatting;
mod github_backup_actions;
mod goal_actions;
mod goal_editor;
mod inventory_actions;
mod inventory_editors;
mod inventory_label;
mod journal_actions;
mod kitchen_actions;
mod kitchen_editors;
mod organizer;
mod project_actions;
mod project_editor;
mod project_wrapup;
mod reminder_actions;
mod reminder_editor;
mod routine_editor;
mod saved_view_actions;
mod saved_view_editor;
mod search;
mod session_editor;
mod shortcuts;
mod sound;
mod state;
mod task_editor;
mod theme;
mod toast;
mod ui;
mod update;
mod views;
mod voice_actions;
mod wellness_actions;

use pcc_core::{AppConfig, AppPaths, ConfigStore};

use crate::app::{Boot, PccApp};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--version") {
        println!("Personal Command Center {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if arguments.iter().any(|argument| argument == "--help") {
        println!(
            "Personal Command Center {}\n\n\
             A local-first personal desktop environment.\n\n\
             Usage: personal-command-center [--help] [--version]\n\n\
             Configuration:  $XDG_CONFIG_HOME/personal-command-center/config.toml\n\
             Data:           $XDG_DATA_HOME/personal-command-center/\n\
             Path overrides: PCC_CONFIG_DIR and PCC_DATA_DIR (absolute paths).\n\
             Launch-at-login is opt-in from Settings.",
            env!("CARGO_PKG_VERSION")
        );
        return Ok(());
    }

    let paths = AppPaths::discover()?;
    let config_store = ConfigStore::new(paths.config_file());
    let (config, config_load_error) = match config_store.load() {
        Ok(Some(config)) => (config, None),
        Ok(None) => (AppConfig::default(), None),
        Err(error) => (AppConfig::default(), Some(error.to_string())),
    };

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Personal Command Center")
            .with_app_id("personal-command-center")
            .with_inner_size([config.window.width, config.window.height])
            .with_min_inner_size([980.0, 640.0])
            .with_maximized(config.window.start_maximized)
            .with_icon(theme::app_icon()),
        renderer: eframe::Renderer::Glow,
        centered: true,
        persist_window: true,
        persistence_path: Some(paths.window_state_file()),
        ..Default::default()
    };

    let boot = Boot {
        paths,
        config,
        config_store,
        config_load_error,
    };

    eframe::run_native(
        "Personal Command Center",
        native_options,
        Box::new(move |creation_context| Ok(Box::new(PccApp::new(creation_context, boot)))),
    )?;
    Ok(())
}
