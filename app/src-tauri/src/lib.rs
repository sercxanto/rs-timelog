//! The desktop app of rs-timelog: the Tauri shell around the domain crates.

pub mod commands;
pub mod dto;
pub mod first_start;
pub mod gtimelog_env;
pub mod input;
pub mod log_cache;
pub mod settings_store;
pub mod state;
pub mod view;
pub mod watch;

use tauri::{AppHandle, Emitter, Manager};

use crate::state::{AppState, Config};

/// File name of the settings file in the app's configuration directory.
const SETTINGS_FILE_NAME: &str = "settings.toml";

/// The event telling the user interface that the log file has changed.
const LOG_CHANGED_EVENT: &str = "log-changed";

/// Runs the app until its window is closed.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE_NAME);
            app.manage(AppState::new(Config::load(settings_path)));
            watch_log_file(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_startup_state,
            commands::complete_first_start,
            commands::get_day_view,
            commands::add_entry,
            commands::open_in_editor,
            input::get_suggestions,
            input::browse_history,
            input::get_footer
        ])
        .run(tauri::generate_context!())
        .expect("error while running rs-timelog");
}

/// Watches the log file in use, in place of the one watched before, and tells
/// the user interface about its changes.
fn watch_log_file(app: &AppHandle) {
    let handle = app.clone();
    // The callback only sends the event: it must not wait for the state, which
    // a command replacing the watcher may be holding.
    app.state::<AppState>().watch_log(move || {
        if let Err(error) = handle.emit(LOG_CHANGED_EVENT, ()) {
            log::warn!("Could not send {LOG_CHANGED_EVENT}: {error}");
        }
    });
}
