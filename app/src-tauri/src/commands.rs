//! The commands the user interface calls.

use std::io;
use std::path::Path;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use timelog_core::{AppendError, ParsedLog, virtual_day};
use timelog_file::{AppendFileError, append_entry, log_file_status, read_log};

use crate::dto::{CommandError, CommandErrorKind, DayView, FirstStartChoice, StartupState};
use crate::state::{AppState, Config, with_system_env};
use crate::view::{Source, build_day_view};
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
    day_view_at(&state, date.as_deref(), now())
}

/// Appends an entry ending now and returns the view of today.
#[tauri::command(async)]
pub fn add_entry(state: State<'_, AppState>, text: String) -> Result<DayView, CommandError> {
    add_entry_at(&state, &text, now)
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
/// one, as seen at `now`. What is read is kept for the suggestions.
pub(crate) fn day_view_at(
    state: &AppState,
    date: Option<&str>,
    now: NaiveDateTime,
) -> Result<DayView, CommandError> {
    let config = state.lock();
    let today = virtual_day(now, config.settings.virtual_midnight);
    let date = date.map_or(Ok(today), parse_date)?;
    let path = config.log_path();
    let (view, log) = read_view(&config, &path, date, today)?;
    state.store_log(path, log);
    Ok(view)
}

/// Appends an entry ending at the time `now` gives to the log file and returns
/// the view of the day it belongs to. What is read then is kept for the
/// suggestions. Nothing is written if the settings leave open which file that
/// is.
pub(crate) fn add_entry_at(
    state: &AppState,
    text: &str,
    now: impl FnOnce() -> NaiveDateTime,
) -> Result<DayView, CommandError> {
    let config = state.lock();
    // Asked for only now: waiting for the lock may have taken a while.
    let now = now();
    if config.log_file_unknown {
        return Err(CommandError::io(format!(
            "The entry was not added, because the settings file {} does not tell which log \
             file to use. Fix that file and restart rs-timelog.",
            config.settings_path.display()
        )));
    }
    let path = config.log_path();
    let vm = config.settings.virtual_midnight;
    append_entry(&path, now, text, vm).map_err(|error| append_error(&path, error))?;
    let today = virtual_day(now, vm);
    let (view, log) = read_view(&config, &path, today, today)?;
    state.store_log(path, log);
    Ok(view)
}

/// Reads the log file at `path` and builds the view of `date`. Returns what was
/// read along with it.
fn read_view(
    config: &Config,
    path: &Path,
    date: NaiveDate,
    today: NaiveDate,
) -> Result<(DayView, ParsedLog), CommandError> {
    let unreadable = |error| read_error(path, &error);
    let log = read_log(path).map_err(unreadable)?;
    // After reading: a file that cannot be read is an error, whatever its status.
    let status = log_file_status(path).map_err(unreadable)?;
    let view = build_day_view(
        &log,
        date,
        today,
        config.settings.virtual_midnight,
        Source {
            log_path: path,
            log_file_status: status,
            settings_error: config.settings_error.clone(),
            adding_disabled: config.log_file_unknown,
        },
    );
    Ok((view, log))
}

/// The failure to read the log file at `path`.
pub(crate) fn read_error(path: &Path, error: &io::Error) -> CommandError {
    CommandError::io(format!("Could not read {}: {error}", path.display()))
}

/// Reads a date `YYYY-MM-DD`.
pub(crate) fn parse_date(text: &str) -> Result<NaiveDate, CommandError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .ok()
        // The years a log file can name. Near chrono's own limits, building
        // the view would panic.
        .filter(|date| (1..=9999).contains(&date.year()))
        .ok_or_else(|| CommandError::io(format!("not a date: {text:?}")))
}

fn append_error(path: &Path, error: AppendFileError) -> CommandError {
    match error {
        AppendFileError::Utf16 => {
            CommandError::io(format!("Nothing was added to {}: {error}", path.display()))
        }
        AppendFileError::Text(error) => CommandError {
            kind: match error {
                AppendError::EmptyText => CommandErrorKind::EmptyText,
                AppendError::ContainsLineBreak => CommandErrorKind::ContainsLineBreak,
            },
            message: error.to_string(),
        },
        // Provisional: task 10 tells the cases apart. After a failed write or
        // sync some of the entry may be in the file.
        AppendFileError::Io(error)
        | AppendFileError::Write { error, .. }
        | AppendFileError::NotSynced(error) => CommandError::io(format!(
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
    use crate::dto::LogFileStatusView;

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
            log_file_unknown: false,
            first_start: None,
        }
    }

    /// The view [`day_view_at`] gives with the settings `config`.
    fn view_of(
        config: &Config,
        date: Option<&str>,
        now: NaiveDateTime,
    ) -> Result<DayView, CommandError> {
        day_view_at(&AppState::new(config.clone()), date, now)
    }

    /// What [`add_entry_at`] gives with the settings `config`, at `now`.
    fn add_to(config: &Config, text: &str, now: NaiveDateTime) -> Result<DayView, CommandError> {
        add_entry_at(&AppState::new(config.clone()), text, || now)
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
        let view = view_of(&config(path.clone()), None, at(27, 1, 59)).unwrap();
        assert_eq!(view.date, "2026-11-26");
        assert!(view.is_today);
        assert_eq!(view.entries.len(), 2);
        assert_eq!(view.log_path, path.to_str().unwrap());
        let view = view_of(&config(path), None, at(27, 2, 0)).unwrap();
        assert_eq!(view.date, "2026-11-27");
        assert!(view.entries.is_empty());
    }

    #[test]
    fn the_virtual_midnight_of_the_settings_applies() {
        let (_directory, path) = log_file();
        let mut config = config(path);
        config.settings.virtual_midnight = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let view = view_of(&config, None, at(27, 8, 59)).unwrap();
        assert_eq!(view.date, "2026-11-26");
        // 08:30 now belongs to the 25th.
        assert_eq!(view.entries.len(), 1);
    }

    #[test]
    fn shows_the_day_asked_for() {
        let (_directory, path) = log_file();
        let view = view_of(&config(path), Some("2026-11-26"), at(28, 12, 0)).unwrap();
        assert_eq!(view.date, "2026-11-26");
        assert!(!view.is_today);
        assert_eq!(view.entries.len(), 2);
    }

    #[test]
    fn the_settings_error_is_part_of_the_view() {
        let (_directory, path) = log_file();
        let mut config = config(path);
        config.settings_error = Some("broken".to_string());
        let view = view_of(&config, None, at(26, 12, 0)).unwrap();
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
            let error = view_of(&config, Some(date), at(26, 12, 0)).unwrap_err();
            assert_eq!(error.kind, CommandErrorKind::Io, "{date:?}");
            assert_eq!(error.message, format!("not a date: {date:?}"));
        }
        // The neighbours of the extreme days can still be computed.
        for date in ["0001-01-01", "9999-12-31"] {
            assert!(view_of(&config, Some(date), at(26, 12, 0)).is_ok());
        }
    }

    #[test]
    fn a_missing_log_file_shows_an_empty_day() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        let view = view_of(&config(path.clone()), None, at(26, 12, 0)).unwrap();
        assert!(view.entries.is_empty());
        assert_eq!(view.log_file_status, LogFileStatusView::Missing);
        assert!(!path.exists());
    }

    #[test]
    fn the_view_says_that_the_folder_of_the_log_file_is_missing() {
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("none");
        let config = config(folder.join("timelog.txt"));
        let view = view_of(&config, None, at(26, 12, 0)).unwrap();
        assert!(view.entries.is_empty());
        assert_eq!(view.log_file_status, LogFileStatusView::FolderMissing);
        assert!(!folder.exists());
    }

    #[test]
    fn the_view_says_that_the_log_file_is_there_also_after_creating_it() {
        let (_directory, path) = log_file();
        let view = view_of(&config(path), None, at(26, 12, 0)).unwrap();
        assert_eq!(view.log_file_status, LogFileStatusView::Exists);

        let directory = TempDir::new().unwrap();
        let new = config(directory.path().join("timelog.txt"));
        let view = add_to(&new, "arrived", at(26, 10, 0)).unwrap();
        assert_eq!(view.log_file_status, LogFileStatusView::Exists);
    }

    /// The configuration from a settings file with `content` in `directory`.
    fn loaded(directory: &TempDir, content: &str) -> Config {
        let path = directory.path().join("settings.toml");
        fs::write(&path, content).unwrap();
        Config::load(path)
    }

    /// The names of the files in a directory.
    fn names(directory: &TempDir) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn adding_is_refused_if_the_settings_file_does_not_tell_the_log_file() {
        let directory = TempDir::new().unwrap();
        for content in [
            "log-file = \"C:\\Users\\you\\timelog.txt\"\n",
            "log-file = 5\n",
        ] {
            for existing in [Some(LOG), None] {
                let mut config = loaded(&directory, content);
                // Stands in for the default log file, which the app shows then
                // and which these tests must not touch.
                let path = directory.path().join("timelog.txt");
                config.settings.log_file = Some(path.clone());
                if let Some(content) = existing {
                    fs::write(&path, content).unwrap();
                }
                let before = names(&directory);

                let error = add_to(&config, "Mail", at(26, 10, 0)).unwrap_err();

                assert_eq!(error.kind, CommandErrorKind::Io);
                let settings = config.settings_path.display().to_string();
                assert!(error.message.contains(&settings), "{}", error.message);
                assert!(error.message.contains("not added"), "{}", error.message);
                assert_eq!(fs::read_to_string(&path).ok().as_deref(), existing);
                assert_eq!(names(&directory), before);
                // The view is still there, and says so.
                let view = view_of(&config, None, at(26, 12, 0)).unwrap();
                assert!(view.adding_disabled);
                assert!(view.settings_error.is_some());
                if existing.is_some() {
                    fs::remove_file(path).unwrap();
                }
            }
        }
    }

    #[test]
    fn an_invalid_settings_file_does_not_redirect_entries() {
        let directory = TempDir::new().unwrap();
        let (_log_directory, path) = log_file();
        for (content, minute) in [
            ("hours = 30\nlog-file = 'LOG'\n", 0),
            ("virtual-midnight = 03:00\nlog-file = 'LOG'\n", 1),
            ("name = Max\nlog-file = 'LOG'\n", 2),
        ] {
            let content = content.replace("LOG", path.to_str().unwrap());
            let config = loaded(&directory, &content);
            // Checked first: writing anywhere else must not even be tried.
            assert_eq!(config.log_path(), path, "{content:?}");

            let view = add_to(&config, "Review", at(26, 10, minute)).unwrap();

            assert!(!view.adding_disabled);
            assert!(view.settings_error.is_some());
            assert_eq!(view.log_path, path.to_str().unwrap());
            let line = format!("2026-11-26 10:{minute:02}: Review\n");
            assert!(fs::read_to_string(&path).unwrap().ends_with(&line));
        }
    }

    #[test]
    fn an_invalid_settings_file_without_a_log_file_entry_allows_adding() {
        let directory = TempDir::new().unwrap();
        let mut config = loaded(&directory, "hours = 30\n# log-file = \"C:\\x\"\n");
        assert_eq!(config.settings.log_file, None);
        // Stands in for the default log file.
        let path = directory.path().join("timelog.txt");
        config.settings.log_file = Some(path.clone());

        let view = add_to(&config, "arrived", at(26, 10, 0)).unwrap();

        assert!(!view.adding_disabled);
        assert_eq!(view.entries.len(), 1);
        assert!(path.is_file());
    }

    #[test]
    fn a_utf16_log_file_is_left_as_it_is_and_said_to_be_so() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, b"\xFF\xFEa\0").unwrap();

        let error = add_to(&config(path.clone()), "Mail", at(26, 10, 0)).unwrap_err();

        assert_eq!(error.kind, CommandErrorKind::Io);
        let start = format!("Nothing was added to {}: ", path.display());
        assert!(error.message.starts_with(&start), "{}", error.message);
        assert!(error.message.contains("UTF-16"), "{}", error.message);
        assert_eq!(fs::read(&path).unwrap(), b"\xFF\xFEa\0");
    }

    #[test]
    fn a_log_file_that_cannot_be_read_is_named_in_the_error() {
        // A directory cannot be read as a file.
        let directory = TempDir::new().unwrap();
        let path = directory.path().to_path_buf();
        let error = view_of(&config(path.clone()), None, at(26, 12, 0)).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        let start = format!("Could not read {}: ", path.display());
        assert!(error.message.starts_with(&start), "{}", error.message);
    }

    #[test]
    fn an_entry_is_appended_and_the_view_of_today_returned() {
        let (_directory, path) = log_file();
        let view = add_to(&config(path.clone()), "  Review ", at(26, 10, 0)).unwrap();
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
        let view = add_to(&config(path), "late", at(27, 1, 0)).unwrap();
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
            let error = add_to(&config(path.clone()), text, at(26, 10, 0)).unwrap_err();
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
        let error = add_to(&config(path.clone()), "a", at(26, 10, 0)).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        let start = format!("Could not save the entry to {}: ", path.display());
        assert!(error.message.starts_with(&start), "{}", error.message);
        assert!(!path.exists());
    }

    #[test]
    fn adding_an_entry_refreshes_the_cache() {
        let (_directory, path) = log_file();
        let state = AppState::new(config(path.clone()));
        add_entry_at(&state, "Review", || at(26, 10, 0)).unwrap();
        // Read again, the file would give no candidates at all.
        fs::remove_file(&path).unwrap();
        let candidates = state
            .with_log(&path, |cache| cache.completion.candidates().to_vec())
            .unwrap();
        assert_eq!(candidates, ["Review", "Mail", "arrived"]);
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
        let view = view_of(&config, None, at(26, 12, 0)).unwrap();
        let sent = serde_json::to_value(view).unwrap();
        assert_eq!(sent["prevDate"], "2026-11-25");
        assert_eq!(sent["isToday"], true);
        assert_eq!(sent["settingsError"], serde_json::Value::Null);
        assert_eq!(sent["addingDisabled"], false);
        assert_eq!(sent["logFileStatus"], "exists");
        assert_eq!(
            serde_json::to_value(LogFileStatusView::FolderMissing).unwrap(),
            "folderMissing"
        );
        assert_eq!(sent.get("totals"), None);
        assert_eq!(
            sent["entries"][0]["durationMinutes"],
            serde_json::Value::Null
        );
        assert_eq!(sent["entries"][1]["kind"], "work");
        let error = add_to(&config, "", at(26, 12, 0)).unwrap_err();
        assert_eq!(serde_json::to_value(error).unwrap()["kind"], "emptyText");
    }
}
