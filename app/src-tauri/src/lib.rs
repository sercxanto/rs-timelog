//! The desktop app of rs-timelog: the Tauri shell around the domain crates.

pub mod commands;
pub mod dto;
pub mod first_start;
pub mod gtimelog_env;
pub mod settings_store;
pub mod state;
pub mod view;

use tauri::Manager;

use crate::state::{AppState, Config};

/// File name of the settings file in the app's configuration directory.
const SETTINGS_FILE_NAME: &str = "settings.toml";

/// Runs the app until its window is closed.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE_NAME);
            app.manage(AppState::new(Config::load(settings_path)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_startup_state,
            commands::complete_first_start,
            commands::get_day_view,
            commands::add_entry
        ])
        .run(tauri::generate_context!())
        .expect("error while running rs-timelog");
}
