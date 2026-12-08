//! The commands the user interface calls.

use std::io;
use std::path::Path;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use timelog_core::{AppendError, ParsedLog, virtual_day};
use timelog_file::{AppendFileError, WriteOutcome, append_entry, log_file_status, read_log};

use crate::dto::{
    AboutLinkView, AddEntryResult, CommandError, CommandErrorKind, DayView, FirstStartChoice,
    LogView, LogViewRequest, MessageCode as Code, MessageView, StartupState,
};
use crate::state::{AppState, Config, with_system_env};
use crate::view::{Source, build_day_view, build_log_view};
use crate::{archive, first_start, gtimelog_env, watch_log_file};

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
    crate::desktop::update_menus(&app);
    startup
}

/// Saves the settings of the first start with the log file chosen.
#[tauri::command(async)]
pub fn complete_first_start(
    app: AppHandle,
    state: State<'_, AppState>,
    choice: FirstStartChoice,
    confirm_unrelated: Option<bool>,
) -> Result<(), CommandError> {
    let confirm_unrelated = confirm_unrelated.unwrap_or(false);
    with_system_env(|env| {
        first_start::complete(&mut state.lock(), env, &choice, confirm_unrelated)
    })?;
    // The chosen file, or its folder, may be another one or new.
    watch_log_file(&app);
    Ok(())
}

/// The selected period, filtered and grouped as requested.
#[tauri::command(async)]
pub fn get_log_view(
    state: State<'_, AppState>,
    request: LogViewRequest,
) -> Result<LogView, CommandError> {
    log_view_at(&state, &request, now())
}

pub(crate) fn log_view_at(
    state: &AppState,
    request: &LogViewRequest,
    now: NaiveDateTime,
) -> Result<LogView, CommandError> {
    let config = state.lock();
    let today = virtual_day(now, config.settings.virtual_midnight);
    let anchor = request.date.as_deref().map_or(Ok(today), parse_date)?;
    let path = config.log_path();
    // First, as finishing an interrupted rewrite changes what is read below.
    let archive_interrupted = config
        .settings
        .archive
        .then(|| archive::interrupted_backup(state, &config, &path))
        .flatten();
    if request.refresh {
        let log = read_log(&path).map_err(|error| read_error(&path, &error))?;
        state.store_log(path.clone(), log);
    }
    let status = log_file_status(&path).map_err(|error| read_error(&path, &error))?;
    state
        .with_log(&path, |cache| {
            let mut view = build_log_view(
                &cache.log,
                anchor,
                today,
                &config.settings,
                config.language(),
                request,
                Source {
                    log_path: &path,
                    log_file_status: status,
                },
            );
            if config.settings.archive {
                view.archive_due = archive::due(&config, &cache.log, today);
                view.archive_interrupted = archive_interrupted;
            }
            view
        })
        .map_err(|error| read_error(&path, &error))
}

/// Appends an entry ending now and returns the view of today, or what is wrong
/// although the entry was added.
#[tauri::command(async)]
pub fn add_entry(state: State<'_, AppState>, text: String) -> Result<AddEntryResult, CommandError> {
    add_entry_at(&state, &text, now, read_log)
}

/// Opens the log file in the program the system uses for it, without waiting for
/// that program. The watcher notices what it changes.
#[tauri::command(async)]
pub fn open_in_editor(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    open_log_file(&state.log_path(), |path| {
        #[cfg(target_os = "linux")]
        if let Some(result) = crate::linux_webkit::open_host_log(&path) {
            return result;
        }
        app.opener()
            .open_path(path, None::<&str>)
            .map_err(|error| error.to_string())
    })
}

/// The version of the app, as built.
#[tauri::command]
pub fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// The page a link of the About dialog leads to.
pub(crate) fn about_url(link: AboutLinkView) -> &'static str {
    match link {
        AboutLinkView::Project => "https://github.com/sercxanto/rs-timelog",
        AboutLinkView::Gtimelog => "https://github.com/gtimelog/gtimelog",
    }
}

/// Opens a link of the About dialog in the default browser.
#[tauri::command(async)]
pub fn open_about_link(app: AppHandle, link: AboutLinkView) -> Result<(), CommandError> {
    let url = about_url(link);
    app.opener().open_url(url, None::<&str>).map_err(|error| {
        let why = error.to_string();
        CommandError::io(
            format!("Could not open {url}: {why}"),
            MessageView::new(Code::OpenLink)
                .with_path(url)
                .with_detail(why),
        )
    })
}

/// Hands the log file at `path` to `open`, if there is one.
pub(crate) fn open_log_file(
    path: &Path,
    open: impl FnOnce(String) -> Result<(), String>,
) -> Result<(), CommandError> {
    let failed = |why: String| {
        CommandError::io(
            format!("Could not open {}: {why}", path.display()),
            MessageView::new(Code::OpenLog)
                .with_path(path.display())
                .with_detail(why),
        )
    };
    if !path
        .try_exists()
        .map_err(|error| failed(error.to_string()))?
    {
        return Err(CommandError::io(
            format!("Log file does not exist: {}", path.display()),
            MessageView::new(Code::LogMissing).with_path(path.display()),
        ));
    }
    // The opener takes text, which must not stand for another file.
    let text = path.to_str().ok_or_else(|| {
        CommandError::io(
            format!(
                "Could not open {}: the path is not valid Unicode",
                path.display()
            ),
            MessageView::new(Code::OpenLogPathNotUnicode).with_path(path.display()),
        )
    })?;
    open(text.to_string()).map_err(failed)
}

/// The current local time.
pub(crate) fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// The failure to add an entry, or to archive, as the settings file does not
/// tell which log file to use.
pub(crate) fn append_blocked(config: &Config) -> CommandError {
    CommandError::io(
        format!(
            "The entry was not added, because the settings file {} does not tell which log \
             file to use. Fix that file and reload settings.",
            config.settings_path.display()
        ),
        MessageView::new(Code::AppendBlocked).with_path(config.settings_path.display()),
    )
}

/// Appends an entry ending at the time `now` gives to the log file and returns
/// the view of the day it belongs to. What is read then, by `read`, is kept for
/// the suggestions. Nothing is written if the settings leave open which file
/// that is.
///
/// An entry that is in the file counts as added, whatever goes wrong
/// afterwards: this is `Ok` then, with the `problem` and without the view if it
/// could not be had. An error says that nothing was added, or, with
/// [`CommandErrorKind::MaybeWritten`], that this is not known.
pub(crate) fn add_entry_at(
    state: &AppState,
    text: &str,
    now: impl FnOnce() -> NaiveDateTime,
    read: impl Fn(&Path) -> io::Result<ParsedLog>,
) -> Result<AddEntryResult, CommandError> {
    let config = state.lock();
    // Asked for only now: waiting for the lock may have taken a while.
    let now = now();
    if config.log_file_unknown {
        return Err(append_blocked(&config));
    }
    let path = config.log_path();
    crate::settings_store::ensure_distinct(&config.settings_path, &path).map_err(|error| {
        let localized = if crate::settings_store::specific_issue(&error)
            .is_some_and(|issue| issue.localized.code == Code::SettingsLogAlias)
        {
            MessageView::new(Code::AppendSettingsConflict)
                .with_path(path.display())
                .with_value(config.settings_path.display().to_string())
                .with_field("log-file")
        } else {
            MessageView::new(Code::AppendVerifyLogPath)
                .with_path(path.display())
                .with_value(config.settings_path.display().to_string())
                .with_detail(&error)
        };
        CommandError::io(error.to_string(), localized)
    })?;
    // Nothing may be appended to a log file that archiving has left in a state
    // only the user can judge. Only while archiving is on: without it, appending
    // does exactly what it always did.
    if config.settings.archive {
        archive::guard_append(&config, &path)?;
    }
    let vm = config.settings.virtual_midnight;
    // Whether the entry is in the file, however it ended.
    let not_synced = match append_entry(&path, now, text, vm) {
        Ok(()) => None,
        Err(error) => Some(append_error(&path, error)?),
    };
    let today = virtual_day(now, vm);
    let mut warnings = Vec::new();
    let (view, problem) = match read_view(&config, &path, today, today, read) {
        Ok((view, log)) => {
            state.store_log(path, log);
            (
                Some(view),
                not_synced.as_ref().map(|warning| warning.0.clone()),
            )
        }
        Err(error) => {
            warnings.push(
                MessageView::new(Code::AppendWrittenNotReread)
                    .with_path(path.display())
                    .with_detail(&error),
            );
            let unread = format!(
                "The entry was added, but {} could not be read again: {error}",
                path.display()
            );
            // Both are to be told.
            (
                None,
                Some(join_problems(
                    unread,
                    not_synced.as_ref().map(|warning| warning.0.clone()),
                )),
            )
        }
    };
    if let Some((_, warning)) = not_synced {
        warnings.push(warning);
    }
    Ok(AddEntryResult {
        view,
        problem,
        warnings,
    })
}

/// The problem to show when the entry was added but could not be read again
/// (`unread`), and perhaps could not be confirmed to be on disk (`not_synced`).
/// Neither text ends with a full stop.
fn join_problems(unread: String, not_synced: Option<String>) -> String {
    match not_synced {
        Some(not_synced) => format!("{unread}. {not_synced}"),
        None => unread,
    }
}

/// Reads the log file at `path` with `read` and builds the view of `date`.
/// Returns what was read along with it.
fn read_view(
    config: &Config,
    path: &Path,
    date: NaiveDate,
    today: NaiveDate,
    read: impl Fn(&Path) -> io::Result<ParsedLog>,
) -> io::Result<(DayView, ParsedLog)> {
    let log = read(path)?;
    // After reading: a file that cannot be read is an error, whatever its status.
    let status = log_file_status(path)?;
    let view = build_day_view(
        &log,
        date,
        today,
        config.settings.virtual_midnight,
        Source {
            log_path: path,
            log_file_status: status,
        },
    );
    Ok((view, log))
}

/// The failure to read the log file at `path`.
pub(crate) fn read_error(path: &Path, error: &io::Error) -> CommandError {
    CommandError::io(
        format!("Could not read {}: {error}", path.display()),
        MessageView::new(Code::ReadLog)
            .with_path(path.display())
            .with_detail(error),
    )
}

/// Reads a date `YYYY-MM-DD`.
pub(crate) fn parse_date(text: &str) -> Result<NaiveDate, CommandError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .ok()
        // The years a log file can name. Near chrono's own limits, building
        // the view would panic.
        .filter(|date| (1..=9999).contains(&date.year()) && date.to_string() == text)
        .ok_or_else(|| {
            CommandError::io(
                format!("not a date: {text:?}"),
                MessageView::new(Code::InvalidDate).with_value(text),
            )
        })
}

/// What a failure to append `error` means. An entry that is in the file, though
/// the system could not confirm that it is safely on disk, is no failure: this
/// is the `Ok` text to show then.
fn append_error(
    path: &Path,
    error: AppendFileError,
) -> Result<(String, MessageView), CommandError> {
    let path = path.display();
    let not_saved = |error: &io::Error, kind, code, rest| CommandError {
        kind,
        message: format!("Could not save the entry to {path}: {error}. {rest}"),
        localized: Box::new(MessageView::new(code).with_path(&path).with_detail(error)),
    };
    let nothing_written = |error: &io::Error| {
        not_saved(
            error,
            CommandErrorKind::Io,
            Code::AppendNotWritten,
            "Nothing was written, so you can try again.",
        )
    };
    Err(match error {
        AppendFileError::Utf16 => CommandError::io(
            format!("Nothing was added to {path}: {error}"),
            MessageView::new(Code::AppendUtf16).with_path(path),
        ),
        AppendFileError::Text(error) => CommandError {
            kind: match error {
                AppendError::EmptyText => CommandErrorKind::EmptyText,
                AppendError::ContainsLineBreak => CommandErrorKind::ContainsLineBreak,
            },
            message: error.to_string(),
            localized: Box::new(MessageView::new(match error {
                AppendError::EmptyText => Code::AppendEmptyText,
                AppendError::ContainsLineBreak => Code::AppendLineBreak,
            })),
        },
        AppendFileError::Io(error)
        | AppendFileError::Write {
            error,
            outcome: WriteOutcome::NothingWritten,
        } => nothing_written(&error),
        // The file may have grown by a part of the entry, or by all of it.
        AppendFileError::Write {
            error,
            outcome: WriteOutcome::Partial | WriteOutcome::Unknown,
        } => not_saved(
            &error,
            CommandErrorKind::MaybeWritten,
            Code::AppendMaybeWritten,
            "Part of it may be in the file now: look at its end before trying again.",
        ),
        AppendFileError::NotSynced(error) => {
            return Ok((
                format!(
                    "The entry was added to {path}, but the system could not confirm that it is \
                 safely on disk: {error}"
                ),
                MessageView::new(Code::AppendWrittenNotSynced)
                    .with_path(path)
                    .with_detail(error),
            ));
        }
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use chrono::{NaiveDate, NaiveTime};
    use tempfile::TempDir;
    use timelog_core::Settings;

    use super::*;
    use crate::dto::{LogFileStatusView, SettingsStatusView};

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

    fn view_of(
        config: &Config,
        date: Option<&str>,
        now: NaiveDateTime,
    ) -> Result<LogView, CommandError> {
        log_view_at(
            &AppState::new(config.clone()),
            &LogViewRequest {
                date: date.map(str::to_string),
                refresh: true,
                ..Default::default()
            },
            now,
        )
    }

    fn entries(view: &LogView) -> Vec<&crate::dto::DayEntryView> {
        let crate::dto::LogRowsView::Chronological { sections } = &view.rows else {
            panic!("expected a chronological view");
        };
        sections
            .iter()
            .flat_map(|section| &section.entries)
            .collect()
    }

    /// What [`add_entry_at`] gives with the settings `config`, at `now`, if the
    /// entry was added and read again without a problem: the view.
    fn add_to(config: &Config, text: &str, now: NaiveDateTime) -> Result<DayView, CommandError> {
        let added = add_entry_at(&AppState::new(config.clone()), text, || now, read_log)?;
        assert_eq!(added.problem, None);
        Ok(added.view.expect("the entry was not read again"))
    }

    /// What the window shows about the settings at the start with `config`.
    fn settings_of(config: &Config) -> SettingsStatusView {
        let mut config = config.clone();
        with_system_env(
            |env| match crate::first_start::startup_state(&mut config, env, || None) {
                StartupState::Ready { settings } => settings,
                StartupState::FirstStart { .. } => panic!("a first start"),
            },
        )
    }

    /// A temporary directory with a log file containing [`LOG`].
    fn log_file() -> (TempDir, PathBuf) {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, LOG).unwrap();
        (directory, path)
    }

    #[cfg(unix)]
    #[test]
    fn failure_to_compare_settings_with_log_does_not_claim_an_alias() {
        let (directory, log) = log_file();
        let settings_path = directory.path().join("settings.toml");
        std::os::unix::fs::symlink(&settings_path, &settings_path).unwrap();
        let mut config = config(log.clone());
        config.settings_path = settings_path;
        let app = AppState::new(config);
        let error = add_entry_at(&app, "Review", || at(26, 12, 0), read_log).unwrap_err();
        let sent = serde_json::to_value(error).unwrap();
        assert_eq!(sent["localized"]["code"], "appendVerifyLogPath");
        assert_eq!(sent["localized"]["path"], log.to_str().unwrap());
        assert!(sent["localized"]["detail"].is_string());
        assert_eq!(fs::read_to_string(log).unwrap(), LOG);
    }

    #[test]
    fn category_search_uses_the_visible_language_and_keeps_original_labels() {
        use crate::dto::{DetailLevelView, LogRowsView};
        let (_dir, path) = log_file();
        fs::write(&path, "2026-11-26 08:00: arrivé\n2026-11-26 08:30: No category: prüfen -- work\n2026-11-26 08:45: lesen\n2026-11-27 08:00: arrivé\n2026-11-27 08:25: schreiben\n").unwrap();
        let mut config = config(path);
        config.settings.language = Some("de".into());
        let state = AppState::new(config);
        for (query, expected_groups, matching, week, average) in [
            (
                "",
                vec![("Ohne Kategorie", 15), ("No category", 30)],
                None,
                None,
                None,
            ),
            (
                "Ohne",
                vec![("Ohne Kategorie", 15)],
                Some(15),
                Some(40),
                Some(20),
            ),
            (
                "No category",
                vec![("No category", 30)],
                Some(30),
                Some(30),
                Some(15),
            ),
        ] {
            let view = log_view_at(
                &state,
                &LogViewRequest {
                    date: Some("2026-11-26".into()),
                    detail: Some(DetailLevelView::Summary),
                    query: query.into(),
                    ..Default::default()
                },
                at(26, 12, 0),
            )
            .unwrap();
            assert_eq!(view.totals.work_minutes, 45);
            let LogRowsView::Aggregated { groups } = &view.rows else {
                panic!("expected categories");
            };
            assert_eq!(
                groups
                    .iter()
                    .map(|group| (group.label.as_str(), group.duration_minutes))
                    .collect::<Vec<_>>(),
                expected_groups
            );
            assert_eq!(
                view.search_totals
                    .as_ref()
                    .map(|totals| totals.matching_minutes),
                matching
            );
            assert_eq!(
                view.search_totals
                    .as_ref()
                    .and_then(|totals| totals.week_minutes),
                week
            );
            assert_eq!(
                view.search_totals
                    .as_ref()
                    .map(|totals| totals.per_day_minutes),
                average
            );
        }
    }

    #[test]
    fn cached_search_rereads_only_on_refresh() {
        let (_dir, path) = log_file();
        fs::write(
            &path,
            "2026-11-26 08:00: arrived\n2026-11-26 09:00: Review\n2026-11-27 08:00: arrived\n",
        )
        .unwrap();
        let mut config = config(path.clone());
        config.settings.detail_level = timelog_core::DetailLevel::Grouped;
        let state = AppState::new(config);
        let mut request = LogViewRequest {
            query: "Review".into(),
            ..Default::default()
        };
        let query = |request: &LogViewRequest| log_view_at(&state, request, at(26, 10, 0)).unwrap();
        let first = query(&request);
        assert_eq!(first.detail, crate::dto::DetailLevelView::Grouped);
        let totals = first.search_totals.unwrap();
        assert_eq!(
            (
                totals.matching_minutes,
                totals.week_minutes,
                totals.per_day_minutes
            ),
            (60, Some(60), 30)
        );

        fs::write(
            &path,
            "2026-11-26 08:00: arrived\n2026-11-26 08:15: Review\n",
        )
        .unwrap();
        assert_eq!(query(&request).totals.work_minutes, 60);
        request.refresh = true;
        assert_eq!(query(&request).totals.work_minutes, 15);
        request.refresh = false;
        assert_eq!(query(&request).totals.work_minutes, 15);
    }

    #[test]
    fn log_view_distinguishes_missing_files_from_read_errors() {
        let temp = TempDir::new().unwrap();
        let path = temp.path().join("timelog.txt");
        let state = AppState::new(config(path.clone()));
        let mut request = LogViewRequest::default();
        assert_eq!(
            log_view_at(&state, &request, at(26, 10, 0))
                .unwrap()
                .log_file_status,
            LogFileStatusView::Missing
        );
        fs::create_dir(&path).unwrap();
        request.refresh = true;
        let error = log_view_at(&state, &request, at(26, 10, 0)).unwrap_err();
        assert!(error.message.contains(&path.display().to_string()));
    }

    #[test]
    fn without_a_date_the_current_virtual_day_is_shown() {
        let (_directory, path) = log_file();
        // Before the virtual midnight it is still the 26th.
        let view = view_of(&config(path.clone()), None, at(27, 1, 59)).unwrap();
        assert_eq!(view.anchor_date, "2026-11-26");
        assert!(view.follows_today);
        assert_eq!(entries(&view).len(), 2);
        assert_eq!(view.log_path, path.to_str().unwrap());
        let view = view_of(&config(path), None, at(27, 2, 0)).unwrap();
        assert_eq!(view.anchor_date, "2026-11-27");
        assert!(entries(&view).is_empty());
    }

    #[test]
    fn the_virtual_midnight_of_the_settings_applies() {
        let (_directory, path) = log_file();
        let mut config = config(path);
        config.settings.virtual_midnight = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let view = view_of(&config, None, at(27, 8, 59)).unwrap();
        assert_eq!(view.anchor_date, "2026-11-26");
        // 08:30 now belongs to the 25th.
        assert_eq!(entries(&view).len(), 1);
    }

    #[test]
    fn next_date_follows_the_virtual_day() {
        let (_directory, path) = log_file();
        let config = config(path);
        // At 01:00 the virtual day is still the 25th.
        let now = at(26, 1, 0);
        let view = view_of(&config, Some("2026-11-25"), now).unwrap();
        assert_eq!(view.next_date, None);
        let view = view_of(&config, Some("2026-11-24"), now).unwrap();
        assert_eq!(view.next_date.as_deref(), Some("2026-11-25"));
    }

    /// Settings naming `log_file` with archiving on.
    fn archiving(log_file: PathBuf) -> Config {
        crate::archive::test_support::config(log_file, None)
    }

    /// The first of the two lines of [`LOG`], which an archiving cuts.
    const FIRST_LINE: &str = "2026-11-26 08:30: arrived\n";

    /// The line ending a log without one gets: CRLF on Windows, LF elsewhere.
    fn platform_eol() -> &'static str {
        timelog_core::platform_line_ending().as_str()
    }

    /// The state of an archiving of [`LOG`] in `directory` that stopped while
    /// rewriting the log file: backup and marker are there, and the log file
    /// holds `log`.
    fn interrupted(directory: &TempDir, log_file: &Path, log: &[u8]) -> PathBuf {
        let archive = directory.path().join("archive");
        crate::archive::test_support::leave_interrupted(
            &archive,
            log_file,
            LOG.as_bytes(),
            0..FIRST_LINE.len(),
        );
        fs::write(log_file, log).unwrap();
        archive
    }

    #[test]
    fn log_view_reports_due_months_only_when_archive_is_on() {
        use crate::dto::{ArchiveDueView, YearMonthView};

        let (_directory, path) = log_file();
        fs::write(
            &path,
            "2026-09-01 08:00: arrived\n2026-09-01 09:00: Mail\n2026-11-30 08:00: arrived\n",
        )
        .unwrap();
        let dec_8 = NaiveDate::from_ymd_opt(2026, 12, 8)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let mut config = config(path.clone());
        let off = view_of(&config, None, dec_8).unwrap();
        assert!(!off.archive_enabled);
        assert_eq!((off.archive_due, off.archive_interrupted), (None, None));

        config.settings.archive = true;
        let on = view_of(&config, None, dec_8).unwrap();
        let september = YearMonthView {
            year: 2026,
            month: 9,
        };
        assert!(on.archive_enabled);
        assert_eq!(
            on.archive_due,
            Some(ArchiveDueView {
                first: september,
                last: september,
                entries: 2
            })
        );
        assert_eq!(on.archive_interrupted, None);
        let sent = serde_json::to_value(on).unwrap();
        assert_eq!(sent["archiveEnabled"], true);
        assert_eq!(sent["archiveDue"]["first"]["month"], 9);
        assert_eq!(sent["archiveDue"]["entries"], 2);

        // With three months kept, September stays.
        config.settings.archive_months = 3;
        assert_eq!(view_of(&config, None, dec_8).unwrap().archive_due, None);
        // The file is not touched by looking.
        assert!(fs::read_to_string(&path).unwrap().starts_with("2026-09-01"));
    }

    #[test]
    fn append_is_blocked_while_interruption_needs_user() {
        let (directory, path) = log_file();
        // The log file was truncated and what was to be written never came.
        let archive = interrupted(&directory, &path, b"");
        let state = AppState::new(archiving(path.clone()));

        let error = add_entry_at(&state, "Review", || at(26, 10, 0), read_log).unwrap_err();

        assert_eq!(error.kind, CommandErrorKind::Io);
        assert_eq!(error.localized.code, Code::AppendArchiveInterrupted);
        let backup = archive.join(timelog_file::ARCHIVE_BACKUP_NAME);
        assert_eq!(error.localized.path.as_deref(), backup.to_str());
        assert!(error.message.contains("not added"), "{}", error.message);
        // Nothing was appended, and nothing of the evidence was touched.
        assert_eq!(fs::read(&path).unwrap(), b"");
        assert!(archive.join(timelog_file::ARCHIVE_MARKER_NAME).exists());
        assert_eq!(fs::read(&backup).unwrap(), LOG.as_bytes());

        let view = log_view_at(
            &state,
            &LogViewRequest {
                refresh: true,
                ..Default::default()
            },
            at(26, 12, 0),
        )
        .unwrap();
        assert_eq!(view.archive_interrupted.as_deref(), backup.to_str());
        // Dealing with it, the user can go on.
        crate::archive::dismiss_interruption(&state).unwrap();
        add_entry_at(&state, "Review", || at(26, 10, 0), read_log).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("2026-11-26 10:00: Review{}", platform_eol())
        );
    }

    #[test]
    fn append_does_not_look_for_an_interruption_while_archiving_is_off() {
        let (directory, path) = log_file();
        let archive = interrupted(&directory, &path, b"");
        let state = AppState::new(config(path.clone()));

        add_entry_at(&state, "Review", || at(26, 10, 0), read_log).unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("2026-11-26 10:00: Review{}", platform_eol())
        );
        assert!(archive.join(timelog_file::ARCHIVE_MARKER_NAME).exists());
        assert!(archive.join(timelog_file::ARCHIVE_BACKUP_NAME).exists());
        let view = view_of(&config(path), None, at(26, 12, 0)).unwrap();
        assert_eq!(view.archive_interrupted, None);
    }

    #[test]
    fn append_finishes_an_interrupted_rewrite_silently() {
        for (log, rewritten) in [(&LOG[FIRST_LINE.len()..], true), (LOG, false)] {
            let (directory, path) = log_file();
            let archive = interrupted(&directory, &path, log.as_bytes());

            let view = add_to(&archiving(path.clone()), "Review", at(26, 10, 0)).unwrap();

            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                format!("{log}2026-11-26 10:00: Review\n"),
                "rewritten: {rewritten}"
            );
            assert_eq!(view.entries.last().unwrap().text, "Review");
            assert!(!archive.join(timelog_file::ARCHIVE_MARKER_NAME).exists());
            assert!(!archive.join(timelog_file::ARCHIVE_BACKUP_NAME).exists());
        }
    }

    #[test]
    fn the_view_finishes_an_interrupted_rewrite_and_reads_the_log_again() {
        let (directory, path) = log_file();
        let state = AppState::new(archiving(path.clone()));
        let request = |refresh| LogViewRequest {
            refresh,
            ..Default::default()
        };
        let first = log_view_at(&state, &request(true), at(26, 12, 0)).unwrap();
        assert_eq!(entries(&first).len(), 2);

        // The app stopped after the rewrite; the cache still holds the old log.
        let archive = interrupted(&directory, &path, &LOG.as_bytes()[FIRST_LINE.len()..]);
        let view = log_view_at(&state, &request(false), at(26, 12, 0)).unwrap();

        assert_eq!(view.archive_interrupted, None);
        assert_eq!(entries(&view).len(), 1);
        assert!(!archive.join(timelog_file::ARCHIVE_MARKER_NAME).exists());
        assert!(!archive.join(timelog_file::ARCHIVE_BACKUP_NAME).exists());
    }

    #[test]
    fn an_archive_folder_that_cannot_hold_an_interruption_does_not_block_appending() {
        // Nothing can be recovered from it, and the log is for adding entries.
        let (directory, path) = log_file();
        for (folder, prepare) in [
            (Some(PathBuf::from("relative/folder")), false),
            (Some(PathBuf::from("/bad\tfolder")), false),
            // A file stands where the folder should be.
            (None, true),
        ] {
            if prepare {
                fs::write(directory.path().join("archive"), "not a folder").unwrap();
            }
            let mut config = archiving(path.clone());
            config.settings.archive_folder = folder;
            add_to(&config, "Review", at(26, 10, 0)).unwrap();
        }
        let reviews = fs::read_to_string(&path).unwrap().matches("Review").count();
        assert_eq!(reviews, 3);
    }

    #[test]
    fn an_archive_folder_that_cannot_be_looked_into_blocks_appending() {
        let (directory, path) = log_file();
        // A marker that cannot be read, as it is a folder.
        let marker = directory
            .path()
            .join("archive")
            .join(timelog_file::ARCHIVE_MARKER_NAME);
        fs::create_dir_all(&marker).unwrap();

        let error = add_to(&archiving(path.clone()), "Review", at(26, 10, 0)).unwrap_err();

        assert_eq!(error.localized.code, Code::ReadLog);
        assert_eq!(
            error.localized.path.as_deref(),
            directory.path().join("archive").to_str()
        );
        assert!(error.message.contains("not added"), "{}", error.message);
        assert_eq!(fs::read_to_string(&path).unwrap(), LOG);
        // Showing the log goes on.
        assert_eq!(
            view_of(&archiving(path), None, at(26, 12, 0))
                .unwrap()
                .archive_interrupted,
            None
        );
    }

    #[test]
    fn about_urls_are_fixed() {
        assert_eq!(
            about_url(AboutLinkView::Project),
            "https://github.com/sercxanto/rs-timelog"
        );
        assert_eq!(
            about_url(AboutLinkView::Gtimelog),
            "https://github.com/gtimelog/gtimelog"
        );
    }

    #[test]
    fn shows_the_day_asked_for() {
        let (_directory, path) = log_file();
        let view = view_of(&config(path), Some("2026-11-26"), at(28, 12, 0)).unwrap();
        assert_eq!(view.anchor_date, "2026-11-26");
        assert!(!view.follows_today);
        assert_eq!(entries(&view).len(), 2);
    }

    #[test]
    fn refuses_what_is_not_a_date_of_a_log_file() {
        let (_directory, path) = log_file();
        let config = config(path);
        for date in [
            "",
            "yesterday",
            "2026-13-01",
            "2026-1-01",
            "2026-01-1",
            "+2026-01-01",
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
        assert!(entries(&view).is_empty());
        assert_eq!(view.log_file_status, LogFileStatusView::Missing);
        assert!(!path.exists());
    }

    #[test]
    fn the_view_says_that_the_folder_of_the_log_file_is_missing() {
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("none");
        let config = config(folder.join("timelog.txt"));
        let view = view_of(&config, None, at(26, 12, 0)).unwrap();
        assert!(entries(&view).is_empty());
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
    fn adding_through_a_log_alias_preserves_settings_bytes() {
        let directory = TempDir::new().unwrap();
        let alias = directory.path().join("log");
        let settings = Settings {
            log_file: Some(alias.clone()),
            ..Settings::default()
        }
        .to_toml()
        .unwrap();
        let config = loaded(&directory, &settings);
        fs::hard_link(&config.settings_path, &alias).unwrap();
        assert!(add_to(&config, "Mail", at(26, 10, 0)).is_err());
        assert_eq!(fs::read_to_string(alias).unwrap(), settings);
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
                // The window starts with a warning, and says that adding is off.
                let settings = settings_of(&config);
                assert!(settings.adding_disabled);
                assert!(settings.error.is_some());
                assert_eq!(settings.log_path, path.to_str().unwrap());
                assert!(view_of(&config, None, at(26, 12, 0)).is_ok());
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

            let settings = settings_of(&config);
            assert!(!settings.adding_disabled);
            assert!(settings.error.is_some());
            assert_eq!(settings.log_path, path.to_str().unwrap());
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

        let settings = settings_of(&config);
        assert!(!settings.adding_disabled);
        assert!(settings.error.is_some());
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
        add_entry_at(&state, "Review", || at(26, 10, 0), read_log).unwrap();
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
        assert_eq!(sent["previousDate"], "2026-11-25");
        assert_eq!(sent["followsToday"], true);
        assert_eq!(sent.get("settingsError"), None);
        assert_eq!(sent.get("addingDisabled"), None);
        assert_eq!(sent["logFileStatus"], "exists");
        assert_eq!(
            serde_json::to_value(LogFileStatusView::FolderMissing).unwrap(),
            "folderMissing"
        );
        assert_eq!(sent["totals"]["workMinutes"], 45);
        assert_eq!(sent["rows"]["kind"], "chronological");
        let rows = &sent["rows"]["sections"][0]["entries"];
        assert_eq!(rows[0]["durationMinutes"], serde_json::Value::Null);
        assert_eq!(rows[1]["kind"], "work");
        let error = add_to(&config, "", at(26, 12, 0)).unwrap_err();
        assert_eq!(serde_json::to_value(error).unwrap()["kind"], "emptyText");
        let maybe = CommandError {
            kind: CommandErrorKind::MaybeWritten,
            message: "m".to_string(),
            localized: Box::new(MessageView::new(Code::AppendMaybeWritten)),
        };
        assert_eq!(serde_json::to_value(maybe).unwrap()["kind"], "maybeWritten");
        let added = AddEntryResult {
            view: None,
            problem: Some("p".to_string()),
            warnings: vec![],
        };
        assert_eq!(
            serde_json::to_value(added).unwrap(),
            serde_json::json!({ "view": null, "problem": "p", "warnings": [] })
        );
    }

    fn denied() -> io::Error {
        io::Error::new(io::ErrorKind::PermissionDenied, "denied")
    }

    #[test]
    fn every_way_to_fail_at_appending_is_told_apart() {
        let path = Path::new("/logs/timelog.txt");
        let start = format!("Could not save the entry to {}: denied. ", path.display());
        let nothing = format!("{start}Nothing was written, so you can try again.");
        let maybe = format!(
            "{start}Part of it may be in the file now: look at its end before trying again."
        );
        let failure = |error| append_error(path, error).unwrap_err();

        for error in [
            AppendFileError::Io(denied()),
            AppendFileError::Write {
                error: denied(),
                outcome: WriteOutcome::NothingWritten,
            },
        ] {
            let error = failure(error);
            assert_eq!(error.kind, CommandErrorKind::Io);
            assert_eq!(error.message, nothing);
            assert_eq!(error.localized.code, Code::AppendNotWritten);
        }
        for outcome in [WriteOutcome::Partial, WriteOutcome::Unknown] {
            let error = failure(AppendFileError::Write {
                error: denied(),
                outcome,
            });
            assert_eq!(error.kind, CommandErrorKind::MaybeWritten);
            assert_eq!(error.message, maybe);
            assert_eq!(error.localized.code, Code::AppendMaybeWritten);
            assert_eq!(error.localized.path.as_deref(), path.to_str());
            assert_eq!(error.localized.detail.as_deref(), Some("denied"));
        }
        // All of it is in the file, which is no failure to add the entry.
        let (english, warning) = append_error(path, AppendFileError::NotSynced(denied())).unwrap();
        assert_eq!(warning.code, Code::AppendWrittenNotSynced);
        assert_eq!(warning.path.as_deref(), path.to_str());
        assert_eq!(
            english,
            format!(
                "The entry was added to {}, but the system could not confirm that it is \
                 safely on disk: denied",
                path.display()
            )
        );
        let error = failure(AppendFileError::Text(AppendError::EmptyText));
        assert_eq!(error.kind, CommandErrorKind::EmptyText);
        let error = failure(AppendFileError::Utf16);
        assert_eq!(error.kind, CommandErrorKind::Io);
        assert!(error.message.starts_with("Nothing was added to /logs"));
    }

    #[test]
    fn both_problems_of_an_added_entry_are_told_as_two_sentences() {
        // `add_entry_at` appends with the real file system, which cannot be
        // made to fail at the sync only: the composition is tested directly.
        let path = Path::new("/logs/timelog.txt");
        let unread = "The entry was added, but /logs/timelog.txt could not be read again: denied";
        let not_synced = append_error(path, AppendFileError::NotSynced(denied()))
            .unwrap()
            .0;
        assert!(!unread.ends_with('.') && !not_synced.ends_with('.'));
        assert_eq!(
            join_problems(unread.to_string(), Some(not_synced.clone())),
            format!("{unread}. {not_synced}")
        );
        assert_eq!(join_problems(unread.to_string(), None), unread);
    }

    #[test]
    fn an_entry_that_was_added_but_not_read_again_is_reported_as_added() {
        let (_directory, path) = log_file();
        let state = AppState::new(config(path.clone()));

        let added = add_entry_at(&state, "Review", || at(26, 10, 0), |_| Err(denied())).unwrap();

        assert_eq!(added.view, None);
        assert_eq!(added.warnings[0].code, Code::AppendWrittenNotReread);
        let problem = added.problem.unwrap();
        assert_eq!(
            problem,
            format!(
                "The entry was added, but {} could not be read again: denied",
                path.display()
            )
        );
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{LOG}2026-11-26 10:00: Review\n")
        );
    }
}
