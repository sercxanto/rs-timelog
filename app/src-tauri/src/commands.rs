//! The commands the user interface calls.

use std::path::Path;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use timelog_core::{AppendError, virtual_day};
use timelog_file::{AppendFileError, append_entry, read_log};

use crate::dto::{CommandError, CommandErrorKind, DayView, FirstStartChoice, StartupState};
use crate::state::{AppState, Config, with_system_env};
use crate::view::build_day_view;
use crate::{first_start, gtimelog_env, watch_log_file};

// The commands run outside the main thread, so a slow disk does not freeze the
// window. Each holds the lock on the state while it works on the log file, which
// keeps two of them from appending at the same time.

/// Whether the first start is still to be completed, and what to show then.
#[tauri::command(async)]
pub fn get_startup_state(app: AppHandle, state: State<'_, AppState>) -> StartupState {
    let startup = with_system_env(|env| {
        first_start::startup_state(&mut state.lock(), env, gtimelog_env::read_gsettings)
    });
    // A settings file that has appeared meanwhile may name another log file.
    watch_log_file(&app);
    startup
}

/// Saves the settings of the first start with the log file chosen.
#[tauri::command(async)]
pub fn complete_first_start(
    app: AppHandle,
    state: State<'_, AppState>,
    choice: FirstStartChoice,
) -> Result<(), CommandError> {
    with_system_env(|env| first_start::complete(&mut state.lock(), env, &choice))?;
    // The chosen file, or its folder, may be another one or new.
    watch_log_file(&app);
    Ok(())
}

/// The view of `date` (`YYYY-MM-DD`), or of the current virtual day without one.
#[tauri::command(async)]
pub fn get_day_view(
    state: State<'_, AppState>,
    date: Option<String>,
) -> Result<DayView, CommandError> {
    day_view_at(&state.lock(), date.as_deref(), now())
}

/// Appends an entry ending now and returns the view of today.
#[tauri::command(async)]
pub fn add_entry(state: State<'_, AppState>, text: String) -> Result<DayView, CommandError> {
    let config = state.lock();
    // Asked for only now: waiting for the lock may have taken a while.
    add_entry_at(&config, &text, now())
}

/// Opens the log file in the program the system uses for it, without waiting for
/// that program. The watcher notices what it changes.
#[tauri::command(async)]
pub fn open_in_editor(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    open_log_file(&state.log_path(), |path| {
        app.opener()
            .open_path(path, None::<&str>)
            .map_err(|error| error.to_string())
    })
}

/// Hands the log file at `path` to `open`, if there is one.
fn open_log_file(
    path: &Path,
    open: impl FnOnce(String) -> Result<(), String>,
) -> Result<(), CommandError> {
    let failed =
        |why: String| CommandError::io(format!("Could not open {}: {why}", path.display()));
    if !path
        .try_exists()
        .map_err(|error| failed(error.to_string()))?
    {
        return Err(CommandError::io(format!(
            "Log file does not exist: {}",
            path.display()
        )));
    }
    // The opener takes text, which must not stand for another file.
    let text = path
        .to_str()
        .ok_or_else(|| failed("the path is not valid Unicode".to_string()))?;
    open(text.to_string()).map_err(failed)
}

/// The current local time.
fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// The view of `date` (`YYYY-MM-DD`), or of the current virtual day without
/// one, as seen at `now`.
fn day_view_at(
    config: &Config,
    date: Option<&str>,
    now: NaiveDateTime,
) -> Result<DayView, CommandError> {
    let today = virtual_day(now, config.settings.virtual_midnight);
    let date = date.map_or(Ok(today), parse_date)?;
    read_view(config, &config.log_path(), date, today)
}

/// Appends an entry ending `now` to the log file and returns the view of the
/// day it belongs to.
fn add_entry_at(config: &Config, text: &str, now: NaiveDateTime) -> Result<DayView, CommandError> {
    let path = config.log_path();
    let vm = config.settings.virtual_midnight;
    append_entry(&path, now, text, vm).map_err(|error| append_error(&path, error))?;
    let today = virtual_day(now, vm);
    read_view(config, &path, today, today)
}

/// Reads the log file at `path` and builds the view of `date`.
fn read_view(
    config: &Config,
    path: &Path,
    date: NaiveDate,
    today: NaiveDate,
) -> Result<DayView, CommandError> {
    let log = read_log(path)
        .map_err(|error| CommandError::io(format!("Could not read {}: {error}", path.display())))?;
    Ok(build_day_view(
        &log,
        date,
        today,
        config.settings.virtual_midnight,
        path,
        config.settings_error.clone(),
    ))
}

/// Reads a date `YYYY-MM-DD`.
fn parse_date(text: &str) -> Result<NaiveDate, CommandError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .ok()
        // The years a log file can name. Near chrono's own limits, building
        // the view would panic.
        .filter(|date| (1..=9999).contains(&date.year()))
        .ok_or_else(|| CommandError::io(format!("not a date: {text:?}")))
}

fn append_error(path: &Path, error: AppendFileError) -> CommandError {
    match error {
        AppendFileError::Text(error) => CommandError {
            kind: match error {
                AppendError::EmptyText => CommandErrorKind::EmptyText,
                AppendError::ContainsLineBreak => CommandErrorKind::ContainsLineBreak,
            },
            message: error.to_string(),
        },
        // After a failed write some of the entry may be in the file.
        AppendFileError::Io(error) => CommandError::io(format!(
            "Could not save the entry to {}: {error} (check the file before trying again)",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use chrono::{NaiveDate, NaiveTime};
    use tempfile::TempDir;
    use timelog_core::Settings;

    use super::*;

    const LOG: &str = "2026-11-26 08:30: arrived\n2026-11-26 09:15: Mail\n";

    fn at(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, day)
            .unwrap()
            .and_hms_opt(hour, minute, 30)
            .unwrap()
    }

    /// Settings naming `log_file`.
    fn config(log_file: PathBuf) -> Config {
        Config {
            settings: Settings {
                log_file: Some(log_file),
                ..Settings::default()
            },
            settings_path: PathBuf::from("settings.toml"),
            settings_error: None,
            first_start: None,
        }
    }

    /// A temporary directory with a log file containing [`LOG`].
    fn log_file() -> (TempDir, PathBuf) {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, LOG).unwrap();
        (directory, path)
    }

    #[test]
    fn without_a_date_the_current_virtual_day_is_shown() {
        let (_directory, path) = log_file();
        // Before the virtual midnight it is still the 26th.
        let view = day_view_at(&config(path.clone()), None, at(27, 1, 59)).unwrap();
        assert_eq!(view.date, "2026-11-26");
        assert!(view.is_today);
        assert_eq!(view.entries.len(), 2);
        assert_eq!(view.log_path, path.to_str().unwrap());
        let view = day_view_at(&config(path), None, at(27, 2, 0)).unwrap();
        assert_eq!(view.date, "2026-11-27");
        assert!(view.entries.is_empty());
    }

    #[test]
    fn the_virtual_midnight_of_the_settings_applies() {
        let (_directory, path) = log_file();
        let mut config = config(path);
        config.settings.virtual_midnight = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let view = day_view_at(&config, None, at(27, 8, 59)).unwrap();
        assert_eq!(view.date, "2026-11-26");
        // 08:30 now belongs to the 25th.
        assert_eq!(view.entries.len(), 1);
    }

    #[test]
    fn shows_the_day_asked_for() {
        let (_directory, path) = log_file();
        let view = day_view_at(&config(path), Some("2026-11-26"), at(28, 12, 0)).unwrap();
        assert_eq!(view.date, "2026-11-26");
        assert!(!view.is_today);
        assert_eq!(view.entries.len(), 2);
    }

    #[test]
    fn the_settings_error_is_part_of_the_view() {
        let (_directory, path) = log_file();
        let mut config = config(path);
        config.settings_error = Some("broken".to_string());
        let view = day_view_at(&config, None, at(26, 12, 0)).unwrap();
        assert_eq!(view.settings_error.as_deref(), Some("broken"));
    }

    #[test]
    fn refuses_what_is_not_a_date_of_a_log_file() {
        let (_directory, path) = log_file();
        let config = config(path);
        for date in [
            "",
            "yesterday",
            "2026-13-01",
            "0000-12-31",
            // The last day chrono knows, which has no next one.
            "+262142-12-31",
        ] {
            let error = day_view_at(&config, Some(date), at(26, 12, 0)).unwrap_err();
            assert_eq!(error.kind, CommandErrorKind::Io, "{date:?}");
            assert_eq!(error.message, format!("not a date: {date:?}"));
        }
        // The neighbours of the extreme days can still be computed.
        for date in ["0001-01-01", "9999-12-31"] {
            assert!(day_view_at(&config, Some(date), at(26, 12, 0)).is_ok());
        }
    }

    #[test]
    fn a_missing_log_file_shows_an_empty_day() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        let view = day_view_at(&config(path.clone()), None, at(26, 12, 0)).unwrap();
        assert!(view.entries.is_empty());
        assert!(!path.exists());
    }

    #[test]
    fn a_log_file_that_cannot_be_read_is_named_in_the_error() {
        // A directory cannot be read as a file.
        let directory = TempDir::new().unwrap();
        let path = directory.path().to_path_buf();
        let error = day_view_at(&config(path.clone()), None, at(26, 12, 0)).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        let start = format!("Could not read {}: ", path.display());
        assert!(error.message.starts_with(&start), "{}", error.message);
    }

    #[test]
    fn an_entry_is_appended_and_the_view_of_today_returned() {
        let (_directory, path) = log_file();
        let view = add_entry_at(&config(path.clone()), "  Review ", at(26, 10, 0)).unwrap();
        // The file has LF line endings, which the new line follows on any system.
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            format!("{LOG}2026-11-26 10:00: Review\n")
        );
        assert_eq!(view.date, "2026-11-26");
        assert!(view.is_today);
        assert_eq!(view.entries.len(), 3);
        assert_eq!(view.entries[2].text, "Review");
        assert_eq!(view.entries[2].duration_minutes, Some(45));
    }

    #[test]
    fn today_is_the_virtual_day_of_the_new_entry() {
        let (_directory, path) = log_file();
        let view = add_entry_at(&config(path), "late", at(27, 1, 0)).unwrap();
        assert_eq!(view.date, "2026-11-26");
        assert_eq!(view.entries.last().unwrap().time, "01:00");
    }

    #[test]
    fn text_that_cannot_be_an_entry_is_refused_and_nothing_written() {
        let (_directory, path) = log_file();
        for (text, kind) in [
            ("   ", CommandErrorKind::EmptyText),
            ("a\nb", CommandErrorKind::ContainsLineBreak),
        ] {
            let error = add_entry_at(&config(path.clone()), text, at(26, 10, 0)).unwrap_err();
            assert_eq!(error.kind, kind, "{text:?}");
            assert!(!error.message.is_empty());
            assert_eq!(fs::read_to_string(&path).unwrap(), LOG);
        }
    }

    #[test]
    fn a_log_file_that_cannot_be_written_is_named_in_the_error() {
        // The directory of a log file is not created.
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("none/timelog.txt");
        let error = add_entry_at(&config(path.clone()), "a", at(26, 10, 0)).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        let start = format!("Could not save the entry to {}: ", path.display());
        assert!(error.message.starts_with(&start), "{}", error.message);
        assert!(!path.exists());
    }

    #[test]
    fn the_log_file_is_opened_by_its_path() {
        let (_directory, path) = log_file();
        let mut opened = None;
        open_log_file(&path, |given| {
            opened = Some(given);
            Ok(())
        })
        .unwrap();
        assert_eq!(opened.as_deref(), path.to_str());
    }

    #[test]
    fn a_missing_log_file_is_not_opened() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        let error = open_log_file(&path, |_| panic!("asked to open it")).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        assert_eq!(
            error.message,
            format!("Log file does not exist: {}", path.display())
        );
        assert!(!path.exists());
    }

    #[test]
    fn a_log_file_that_cannot_be_opened_is_named_in_the_error() {
        let (_directory, path) = log_file();
        let error = open_log_file(&path, |_| Err("no program".to_string())).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        assert_eq!(
            error.message,
            format!("Could not open {}: no program", path.display())
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_log_file_whose_path_is_not_unicode_is_not_opened() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let directory = TempDir::new().unwrap();
        let path = directory.path().join(OsStr::from_bytes(b"log\xff.txt"));
        fs::write(&path, LOG).unwrap();
        // As text, the path would name another file.
        let error = open_log_file(&path, |_| panic!("asked to open it")).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        let start = format!("Could not open {}: ", path.display());
        assert!(error.message.starts_with(&start), "{}", error.message);
    }

    #[test]
    fn views_and_errors_are_sent_as_the_user_interface_expects_them() {
        let (_directory, path) = log_file();
        let config = config(path);
        let view = day_view_at(&config, None, at(26, 12, 0)).unwrap();
        let sent = serde_json::to_value(view).unwrap();
        assert_eq!(sent["prevDate"], "2026-11-25");
        assert_eq!(sent["isToday"], true);
        assert_eq!(sent["settingsError"], serde_json::Value::Null);
        assert_eq!(sent["totals"]["workMinutes"], 45);
        assert_eq!(
            sent["entries"][0]["durationMinutes"],
            serde_json::Value::Null
        );
        assert_eq!(sent["entries"][1]["kind"], "work");
        let error = add_entry_at(&config, "", at(26, 12, 0)).unwrap_err();
        assert_eq!(serde_json::to_value(error).unwrap()["kind"], "emptyText");
    }
}
