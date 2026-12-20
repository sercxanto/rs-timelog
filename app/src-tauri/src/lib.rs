//! The desktop app of rs-timelog: the Tauri shell around the domain crates.

mod app_menu;
mod archive;
mod autostart;
pub mod commands;
mod desktop;
pub mod dto;
pub mod first_start;
pub mod gtimelog_env;
pub mod input;
#[cfg(target_os = "linux")]
mod linux_webkit;
mod locale;
pub mod log_cache;
pub mod preferences;
pub mod report;
pub mod settings_store;
pub mod state;
pub mod view;
pub mod watch;

use std::io::{self, Write};

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_log::{
    RotationStrategy, Target, TargetKind, TimezoneStrategy, attach_logger, fern,
};

use crate::state::{AppState, Config};

/// File name of the settings file in the app's configuration directory.
const SETTINGS_FILE_NAME: &str = "settings.toml";

/// The label of the main window, the default of tauri.conf.json.
const MAIN_WINDOW_LABEL: &str = "main";

/// The event telling the user interface that the log file has changed.
const LOG_CHANGED_EVENT: &str = "log-changed";

/// The size, in bytes, at which the file of warnings is set aside for a new one.
const MAX_WARNING_FILE_SIZE: u128 = 1_000_000;

/// Runs the desktop app until the process exits.
pub fn run() {
    #[cfg(target_os = "linux")]
    if let Err(error) = linux_webkit::prepare() {
        eprintln!("Could not start with the compatible WebKit renderer: {error}");
    }
    tauri::Builder::default()
        // First, as the plugin has to end a second instance before anything else
        // of it starts.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            desktop::focus_main_window(app)
        }))
        // Early, so that the warnings of everything after it are kept.
        .plugin(warning_log())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("rs-timelog")
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::SIZE
                        | tauri_plugin_window_state::StateFlags::POSITION,
                )
                .build(),
        )
        .on_menu_event(desktop::handle_menu_event)
        .on_window_event(desktop::handle_window_event)
        .setup(|app| {
            let settings_path = app.path().app_config_dir()?.join(SETTINGS_FILE_NAME);
            let mut state = AppState::new(Config::load(settings_path));
            state.autostart = Some(Box::new(autostart::Native::new(app.handle())));
            app.manage(autostart::Registration::new(autostart::Native::new(
                app.handle(),
            )));
            app.manage(state);
            watch_log_file(app.handle());
            desktop::setup(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            autostart::get_autostart_status,
            autostart::set_autostart,
            preferences::get_preferences,
            preferences::save_preferences,
            preferences::reload_preferences,
            desktop::desktop_platform,
            desktop::quit_app,
            commands::get_startup_state,
            commands::retry_settings,
            commands::open_settings_file,
            commands::complete_first_start,
            commands::get_log_view,
            commands::add_entry,
            commands::open_in_editor,
            commands::app_version,
            commands::open_about_link,
            archive::get_archive_preview,
            archive::archive_old_entries,
            archive::dismiss_archive_interruption,
            archive::open_archive_folder,
            input::get_suggestions,
            input::browse_history,
            input::get_footer,
            report::get_report,
            report::copy_report,
            report::save_report
        ])
        .build(tauri::generate_context!())
        .expect("error while building rs-timelog")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if matches!(_event, tauri::RunEvent::Reopen { .. }) {
                desktop::focus_main_window(_app);
            }
        });
}

/// Sends warnings and errors to a file in the platform's log folder and to
/// stderr, which an app started without a console loses.
///
/// This stands in for the plugin of `tauri-plugin-log`, which ends the app if it
/// cannot open the file. Here stderr alone gets the warnings then.
fn warning_log() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("warning-log")
        .setup(|app, _api| {
            let file = Target::new(TargetKind::LogDir { file_name: None });
            let (logger, no_file) = match warning_logger([file, stderr_target()]).split(app) {
                Ok(logger) => (logger, None),
                Err(error) => (warning_logger([stderr_target()]).split(app)?, Some(error)),
            };
            let (_, max_level, logger) = logger;
            attach_logger(max_level, logger)?;
            if let Some(error) = no_file {
                log::warn!("Not writing warnings to a file: {error}");
            }
            Ok(())
        })
        .build()
}

fn warning_logger(targets: impl IntoIterator<Item = Target>) -> tauri_plugin_log::Builder {
    tauri_plugin_log::Builder::new()
        .level(log::LevelFilter::Warn)
        .targets(targets)
        .max_file_size(MAX_WARNING_FILE_SIZE)
        // One older file. `KeepOne` would delete the full file instead.
        .rotation_strategy(RotationStrategy::KeepSome(1))
        .timezone_strategy(TimezoneStrategy::UseLocal)
}

/// Stderr, dropping what cannot be written. The plugin's own stderr target
/// panics instead, and so a warning would end an app whose terminal is gone.
fn stderr_target() -> Target {
    let print = fern::Output::call(|record| {
        let _ = writeln!(io::stderr(), "{}", record.args());
    });
    Target::new(TargetKind::Dispatch(fern::Dispatch::new().chain(print)))
}

/// Watches the log file in use, in place of the one watched before, and tells
/// the user interface about its changes.
fn watch_log_file(app: &AppHandle) {
    watch_log_events(&app.state::<AppState>(), log_change_emitter(app));
}

fn log_change_emitter(app: &AppHandle) -> impl Fn(&'static str) + Send + 'static {
    let handle = app.clone();
    move |event| {
        if let Err(error) = handle.emit(event, ()) {
            log::warn!("Could not send {event}: {error}");
        }
    }
}

fn watch_log_events(state: &AppState, emit: impl Fn(&'static str) + Send + 'static) {
    // A callback must not acquire the config lock during watcher replacement.
    state.watch_log(move || emit(LOG_CHANGED_EVENT));
}
