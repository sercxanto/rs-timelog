//! The commands the user interface calls.

use std::io;
use std::path::Path;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use timelog_core::{AppendError, ParsedLog, virtual_day};
use timelog_file::{
    AppendFileError, LogFileStatus, WriteOutcome, append_entry, log_file_status, read_log,
};

use crate::dto::{
    AboutLinkView, AddEntryResult, CommandError, FirstStartChoice, LogView, LogViewRequest,
    MessageCode as Code, MessageView, StartupState,
};
use crate::state::{AppState, with_system_env};
use crate::view::{Source, build_log_view};
use crate::{archive, first_start, gtimelog_env};

// The commands run outside the main thread, so a slow disk does not freeze the
// window. Each holds the lock on the state while it works on the log file, which
// keeps two of them from appending at the same time.

/// Whether the first start is still to be completed, and what to show then.
#[tauri::command(async)]
pub fn get_startup_state(app: AppHandle, state: State<'_, AppState>) -> StartupState {
    let startup = with_system_env(|env| {
        first_start::startup_state(&mut state.lock(), env, gtimelog_env::read_gsettings)
    });
    crate::desktop::update_menus(&app);
    startup
}

#[tauri::command(async)]
pub fn retry_settings(app: AppHandle, state: State<'_, AppState>) -> StartupState {
    let startup = with_system_env(|env| retry_config(&state, env, gtimelog_env::read_gsettings));
    crate::desktop::update_menus(&app);
    startup
}

pub(crate) fn retry_config(
    state: &AppState,
    env: &timelog_core::Env,
    gsettings: impl FnOnce() -> Option<timelog_core::GtimelogValues>,
) -> StartupState {
    let mut config = state.lock();
    if config.settings_error.is_some() {
        let (load, _) = config.read_settings();
        config.replace_settings(load);
        state.reset_log();
    }
    first_start::startup_state(&mut config, env, gsettings)
}

/// Saves the settings of the first start with the log file chosen.
#[tauri::command(async)]
pub fn complete_first_start(
    state: State<'_, AppState>,
    choice: FirstStartChoice,
    confirm_unrelated: Option<bool>,
) -> Result<(), CommandError> {
    let confirm_unrelated = confirm_unrelated.unwrap_or(false);
    with_system_env(|env| first_start::complete(&mut state.lock(), env, &choice, confirm_unrelated))
}

/// The selected period, filtered and grouped as requested.
#[tauri::command(async)]
pub fn get_log_view(
    app: AppHandle,
    state: State<'_, AppState>,
    request: LogViewRequest,
) -> Result<LogView, CommandError> {
    log_view_with_events(&state, &request, now(), crate::log_change_emitter(&app))
}

#[cfg(test)]
pub(crate) fn log_view_at(
    state: &AppState,
    request: &LogViewRequest,
    now: NaiveDateTime,
) -> Result<LogView, CommandError> {
    log_view_with_events(state, request, now, |_| {})
}

pub(crate) fn log_view_with_events(
    state: &AppState,
    request: &LogViewRequest,
    now: NaiveDateTime,
    emit: impl Fn(&'static str) + Send + 'static,
) -> Result<LogView, CommandError> {
    let config = state.lock();
    let today = virtual_day(now, config.settings.virtual_midnight);
    let anchor = request.date.as_deref().map_or(Ok(today), parse_date)?;
    let path = config.active_log_path()?;
    if request.refresh {
        state.replace_watcher(&path, move || emit(crate::LOG_CHANGED_EVENT));
    }
    // Settle an interrupted rewrite before using the log.
    let archive_interrupted = config
        .settings
        .archive
        .then(|| archive::interrupted_backup(state, &config, &path))
        .flatten();
    let status = log_file_status(&path).map_err(|error| {
        state.clear_cache();
        read_error(&path, &error)
    })?;
    // Removal may be visible before the notification, or with no watcher.
    if request.refresh || status != LogFileStatus::Exists {
        state.clear_cache();
    }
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

/// Appends an entry and returns any warnings about the completed write.
#[tauri::command(async)]
pub fn add_entry(state: State<'_, AppState>, text: String) -> Result<AddEntryResult, CommandError> {
    add_entry_at(&state, &text, now, read_log)
}

/// Opens the log file in the program the system uses for it, without waiting for
/// that program. The watcher notices what it changes.
#[tauri::command(async)]
pub fn open_in_editor(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    open_active_log(&state, |path| open_path(&app, path))
}

#[tauri::command(async)]
pub fn open_settings_file(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    open_recovery_settings(&state, |path| open_path(&app, path))
}

pub(crate) fn open_recovery_settings(
    state: &AppState,
    open: impl FnOnce(String) -> Result<(), String>,
) -> Result<(), CommandError> {
    let config = state.lock();
    let path = &config.settings_path;
    let failed = |why: String| {
        CommandError::failed(
            MessageView::new(Code::OpenSettings)
                .with_path(path.display())
                .with_detail(why),
        )
    };
    if config.settings_error.is_none() {
        return Err(failed("Settings recovery is inactive".to_owned()));
    }
    if let Some(issue) = config.settings_alias() {
        return Err(CommandError::failed(issue));
    }
    let text = path.to_str().ok_or_else(|| {
        CommandError::failed(
            MessageView::new(Code::OpenLogPathNotUnicode).with_path(path.display()),
        )
    })?;
    open(text.to_owned()).map_err(failed)
}

fn open_path(app: &AppHandle, path: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    if let Some(result) = crate::linux_webkit::open_host_log(&path) {
        return result;
    }
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|error| error.to_string())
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
        CommandError::failed(
            MessageView::new(Code::OpenLink)
                .with_path(url)
                .with_detail(why),
        )
    })
}

pub(crate) fn open_active_log(
    state: &AppState,
    open: impl FnOnce(String) -> Result<(), String>,
) -> Result<(), CommandError> {
    let config = state.lock();
    open_log_file(&config.active_log_path()?, open)
}

/// Hands the log file at `path` to `open`, if there is one.
pub(crate) fn open_log_file(
    path: &Path,
    open: impl FnOnce(String) -> Result<(), String>,
) -> Result<(), CommandError> {
    let failed = |why: String| {
        CommandError::failed(
            MessageView::new(Code::OpenLog)
                .with_path(path.display())
                .with_detail(why),
        )
    };
    if !path
        .try_exists()
        .map_err(|error| failed(error.to_string()))?
    {
        return Err(CommandError::failed(
            MessageView::new(Code::LogMissing).with_path(path.display()),
        ));
    }
    // The opener takes text, which must not stand for another file.
    let text = path.to_str().ok_or_else(|| {
        CommandError::failed(
            MessageView::new(Code::OpenLogPathNotUnicode).with_path(path.display()),
        )
    })?;
    open(text.to_string()).map_err(failed)
}

/// The current local time.
pub(crate) fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// Once the entry is in the file, sync and read-back failures are warnings.
/// Only a write failure can leave it uncertain whether the entry was added.
pub(crate) fn add_entry_at(
    state: &AppState,
    text: &str,
    now: impl FnOnce() -> NaiveDateTime,
    read: impl Fn(&Path) -> io::Result<ParsedLog>,
) -> Result<AddEntryResult, CommandError> {
    let config = state.lock();
    // Asked for only now: waiting for the lock may have taken a while.
    let now = now();
    let path = config.active_log_path()?;
    crate::settings_store::ensure_distinct(&config.settings_path, &path).map_err(|error| {
        let message = if crate::settings_store::specific_issue(&error)
            .is_some_and(|issue| issue.code == Code::SettingsLogAlias)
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
        CommandError::failed(message)
    })?;
    state.clear_cache();
    // Nothing may be appended to a log file that archiving has left in a state
    // only the user can judge. Only while archiving is on: without it, appending
    // does exactly what it always did.
    if config.settings.archive {
        archive::guard_append(&config, &path)?;
    }
    let vm = config.settings.virtual_midnight;
    let not_synced = match append_entry(&path, now, text, vm) {
        Ok(()) => None,
        Err(error) => Some(append_error(&path, error)?),
    };
    let mut warnings = Vec::new();
    if let Err(error) = state.reread_log(&path, read) {
        warnings.push(
            MessageView::new(Code::AppendWrittenNotReread)
                .with_path(path.display())
                .with_detail(error),
        );
    }
    if let Some(warning) = not_synced {
        warnings.push(warning);
    }
    Ok(AddEntryResult { warnings })
}

/// The failure to read the log file at `path`.
pub(crate) fn read_error(path: &Path, error: &io::Error) -> CommandError {
    CommandError::failed(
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
        .ok_or_else(|| CommandError::failed(MessageView::new(Code::InvalidDate).with_value(text)))
}

/// A sync failure leaves the entry in the file and only warrants a warning.
fn append_error(path: &Path, error: AppendFileError) -> Result<MessageView, CommandError> {
    let message = |code, error: io::Error| {
        MessageView::new(code)
            .with_path(path.display())
            .with_detail(error)
    };
    Err(match error {
        AppendFileError::Utf16 => {
            CommandError::failed(MessageView::new(Code::AppendUtf16).with_path(path.display()))
        }
        AppendFileError::Text(error) => CommandError::failed(MessageView::new(match error {
            AppendError::EmptyText => Code::AppendEmptyText,
            AppendError::ContainsLineBreak => Code::AppendLineBreak,
        })),
        AppendFileError::Io(error)
        | AppendFileError::Write {
            error,
            outcome: WriteOutcome::NothingWritten,
        } => CommandError::failed(message(Code::AppendNotWritten, error)),
        AppendFileError::Write {
            error,
            outcome: WriteOutcome::Partial | WriteOutcome::Unknown,
        } => CommandError::maybe_written(message(Code::AppendMaybeWritten, error)),
        AppendFileError::NotSynced(error) => {
            return Ok(message(Code::AppendWrittenNotSynced, error));
        }
    })
}

#[cfg(test)]
mod tests {
    use crate::dto::CommandErrorKind;
    use std::fs;
    use std::path::PathBuf;

    use chrono::{NaiveDate, NaiveTime};
    use tempfile::TempDir;
    use timelog_core::Settings;

    use super::*;
    use crate::dto::LogFileStatusView;
    use crate::state::Config;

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
            previous_log_path: None,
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

    /// Add an entry without warnings and load the resulting log view.
    fn add_to(config: &Config, text: &str, now: NaiveDateTime) -> Result<LogView, CommandError> {
        let state = AppState::new(config.clone());
        let added = add_entry_at(&state, text, || now, read_log)?;
        assert!(added.warnings.is_empty());
        log_view_at(&state, &LogViewRequest::default(), now)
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
        assert_eq!(sent["message"]["code"], "appendVerifyLogPath");
        assert_eq!(sent["message"]["path"], log.to_str().unwrap());
        assert!(sent["message"]["detail"].is_string());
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
    fn failed_refresh_does_not_serve_old_search_results() {
        let (_dir, path) = log_file();
        let state = AppState::new(config(path.clone()));
        let view = |request| log_view_at(&state, &request, at(26, 10, 0));
        view(LogViewRequest::default()).unwrap();
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let refresh = view(LogViewRequest {
            refresh: true,
            ..Default::default()
        });
        assert_eq!(refresh.unwrap_err().message.code, Code::ReadLog);
        assert!(!state.has_log_cache());
        let search = || {
            view(LogViewRequest {
                query: "Review".into(),
                ..Default::default()
            })
        };
        assert_eq!(search().unwrap_err().message.code, Code::ReadLog);
        fs::remove_dir(&path).unwrap();
        fs::write(
            &path,
            "2026-11-26 08:00: arrived\n2026-11-26 08:15: Review\n",
        )
        .unwrap();
        assert_eq!(search().unwrap().totals.work_minutes, 15);
    }

    #[cfg(unix)]
    #[test]
    fn failed_status_discards_cache() {
        let (_dir, path) = log_file();
        let state = AppState::new(config(path.clone()));
        let view = || log_view_at(&state, &LogViewRequest::default(), at(26, 10, 0));
        view().unwrap();
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&path, &path).unwrap();
        assert_eq!(view().unwrap_err().message.code, Code::ReadLog);
        assert!(!state.has_log_cache());
    }

    #[test]
    fn only_explicit_refresh_starts_watching() {
        let (_dir, path) = log_file();
        let state = AppState::new(config(path));
        let now = at(26, 12, 0);
        log_view_at(&state, &LogViewRequest::default(), now).unwrap();
        assert!(!state.has_log_watcher());
        log_view_at(
            &state,
            &LogViewRequest {
                refresh: true,
                ..Default::default()
            },
            now,
        )
        .unwrap();
        assert!(state.has_log_watcher());
    }

    fn refresh(state: &AppState) -> (LogView, std::sync::mpsc::Receiver<&'static str>) {
        let (send, events) = std::sync::mpsc::channel();
        let view = log_view_with_events(
            state,
            &LogViewRequest {
                refresh: true,
                ..Default::default()
            },
            at(26, 12, 0),
            move |event| {
                let _ = send.send(event);
            },
        )
        .unwrap();
        (view, events)
    }

    fn assert_refresh_and_external_edit(state: &AppState, target: &Path) {
        use std::io::Write;
        use std::time::{Duration, Instant};

        let (refreshed, events) = refresh(state);
        assert_eq!(entries(&refreshed).last().unwrap().text, "Mail");
        // Some platforms also report changes made just before registration.
        let start = Instant::now();
        while events.recv_timeout(Duration::from_secs(1)).is_ok() {
            assert!(start.elapsed() < Duration::from_secs(10));
        }
        writeln!(
            fs::OpenOptions::new().append(true).open(target).unwrap(),
            "2026-11-26 10:00: Review"
        )
        .unwrap();
        assert_eq!(
            events.recv_timeout(Duration::from_secs(10)).unwrap(),
            "log-changed"
        );
        let normal = log_view_at(state, &LogViewRequest::default(), at(26, 12, 0)).unwrap();
        assert_eq!(entries(&normal).last().unwrap().text, "Review");
    }

    #[test]
    fn refresh_finds_new_folder() {
        let dir = TempDir::new().unwrap();
        let folder = dir.path().join("new");
        let path = folder.join("timelog.txt");
        let state = AppState::new(config(path.clone()));
        let (initial, _) = refresh(&state);
        assert_eq!(initial.log_file_status, LogFileStatusView::FolderMissing);
        assert!(!state.has_log_watcher());
        fs::create_dir(&folder).unwrap();
        fs::write(&path, LOG).unwrap();
        log_view_at(&state, &LogViewRequest::default(), at(26, 12, 0)).unwrap();
        assert!(!state.has_log_watcher());
        assert_refresh_and_external_edit(&state, &path);
    }

    #[test]
    fn refresh_follows_recreated_folder() {
        let dir = TempDir::new().unwrap();
        let folder = dir.path().join("logs");
        let path = folder.join("timelog.txt");
        fs::create_dir(&folder).unwrap();
        fs::write(&path, "").unwrap();
        let state = AppState::new(config(path.clone()));
        refresh(&state);
        fs::remove_dir_all(&folder).unwrap();
        fs::create_dir(&folder).unwrap();
        fs::write(&path, LOG).unwrap();
        assert_refresh_and_external_edit(&state, &path);
    }

    #[cfg(unix)]
    #[test]
    fn refresh_follows_retargeted_link() {
        use std::os::unix::fs::symlink;
        let dir = TempDir::new().unwrap();
        let other = TempDir::new().unwrap();
        let link = dir.path().join("timelog.txt");
        let first = dir.path().join("old.txt");
        fs::write(&first, "").unwrap();
        symlink(first, &link).unwrap();
        let state = AppState::new(config(link.clone()));
        refresh(&state);
        let target = other.path().join("real.txt");
        fs::write(&target, LOG).unwrap();
        fs::remove_file(&link).unwrap();
        symlink(&target, &link).unwrap();
        assert_refresh_and_external_edit(&state, &target);
    }

    #[cfg(unix)]
    #[test]
    fn refresh_finds_dangling_link_target() {
        let dir = TempDir::new().unwrap();
        let other = TempDir::new().unwrap();
        let link = dir.path().join("timelog.txt");
        let target = other.path().join("real.txt");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let state = AppState::new(config(link));
        let (initial, _) = refresh(&state);
        assert_eq!(initial.log_file_status, LogFileStatusView::Missing);
        assert!(state.has_log_watcher());
        fs::write(&target, LOG).unwrap();
        assert_refresh_and_external_edit(&state, &target);
    }

    #[test]
    fn missing_file_or_folder_empties_cached_search_and_suggestions() {
        for missing in [LogFileStatusView::Missing, LogFileStatusView::FolderMissing] {
            let dir = TempDir::new().unwrap();
            let folder = dir.path().join("logs");
            let path = folder.join("timelog.txt");
            fs::create_dir(&folder).unwrap();
            fs::write(&path, LOG).unwrap();
            let state = AppState::new(config(path.clone()));
            let search = || {
                log_view_at(
                    &state,
                    &LogViewRequest {
                        query: "Mail".into(),
                        ..Default::default()
                    },
                    at(26, 12, 0),
                )
                .unwrap()
            };
            assert_eq!(search().totals.work_minutes, 45);
            assert_eq!(crate::input::suggestions(&state, "Mail").unwrap().len(), 1);
            if missing == LogFileStatusView::Missing {
                fs::remove_file(&path).unwrap();
            } else {
                fs::rename(&folder, dir.path().join("moved")).unwrap();
            }
            let view = search();
            assert_eq!(view.log_file_status, missing);
            assert_eq!(view.totals.work_minutes, 0);
            assert!(entries(&view).is_empty());
            assert!(
                crate::input::suggestions(&state, "Mail")
                    .unwrap()
                    .is_empty()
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
        assert_eq!(error.message.code, Code::ReadLog);
        assert_eq!(error.message.path, Some(path.display().to_string()));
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

    fn unreadable_interrupted_log() -> (TempDir, AppState) {
        let (dir, path) = log_file();
        let state = AppState::new(archiving(path.clone()));
        state.with_log(&path, |_| ()).unwrap();
        interrupted(&dir, &path, LOG.as_bytes());
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        (dir, state)
    }

    #[test]
    fn failed_recovery_read_discards_cache_before_search() {
        let (_dir, state) = unreadable_interrupted_log();
        let request = LogViewRequest {
            query: "Mail".into(),
            ..Default::default()
        };
        let error = log_view_at(&state, &request, at(26, 12, 0)).unwrap_err();
        assert_eq!(error.message.code, Code::ReadLog);
        assert!(!state.has_log_cache());
    }

    #[test]
    fn failed_recovery_read_discards_cache_when_append_is_blocked() {
        let (_dir, state) = unreadable_interrupted_log();
        let error = add_entry_at(&state, "Review", || at(26, 12, 0), read_log).unwrap_err();
        assert_eq!(error.message.code, Code::ReadLog);
        assert!(!state.has_log_cache());
    }

    #[test]
    fn failed_recovery_read_discards_cache_on_dismissal() {
        let (_dir, state) = unreadable_interrupted_log();
        assert!(archive::dismiss_interruption(&state).is_err());
        assert!(!state.has_log_cache());
    }

    #[test]
    fn recovery_before_rewrite_uses_the_log_that_matched_the_backup() {
        let (dir, path) = log_file();
        let state = AppState::new(archiving(path.clone()));
        fs::write(&path, "").unwrap();
        state.with_log(&path, |_| ()).unwrap();
        interrupted(&dir, &path, LOG.as_bytes());
        let view = log_view_at(&state, &LogViewRequest::default(), at(26, 12, 0)).unwrap();
        assert_eq!(view.archive_interrupted, None);
        assert_eq!(view.totals.work_minutes, 45);
    }

    #[test]
    fn interrupted_rewrite_shows_the_actual_log_beside_the_warning() {
        let (dir, path) = log_file();
        let state = AppState::new(archiving(path.clone()));
        state.with_log(&path, |_| ()).unwrap();
        interrupted(&dir, &path, b"");
        let view = log_view_at(&state, &LogViewRequest::default(), at(26, 12, 0)).unwrap();
        assert!(view.archive_interrupted.is_some());
        assert!(entries(&view).is_empty());
    }

    #[test]
    fn append_is_blocked_while_interruption_needs_user() {
        let (directory, path) = log_file();
        // The log file was truncated and what was to be written never came.
        let archive = interrupted(&directory, &path, b"");
        let state = AppState::new(archiving(path.clone()));

        let error = add_entry_at(&state, "Review", || at(26, 10, 0), read_log).unwrap_err();

        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::AppendArchiveInterrupted);
        let backup = archive.join(timelog_file::ARCHIVE_BACKUP_NAME);
        assert_eq!(error.message.path.as_deref(), backup.to_str());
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
            assert_eq!(entries(&view).last().unwrap().text, "Review");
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

        assert_eq!(error.message.code, Code::ReadLog);
        assert_eq!(
            error.message.path.as_deref(),
            directory.path().join("archive").to_str()
        );
        assert_eq!(error.kind, CommandErrorKind::Failed);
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
            assert_eq!(error.kind, CommandErrorKind::Failed, "{date:?}");
            assert_eq!(error.message.code, Code::InvalidDate);
            assert_eq!(error.message.value.as_deref(), Some(date));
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
    fn a_utf16_log_file_is_left_as_it_is_and_said_to_be_so() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, b"\xFF\xFEa\0").unwrap();

        let error = add_to(&config(path.clone()), "Mail", at(26, 10, 0)).unwrap_err();

        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::AppendUtf16);
        assert_eq!(error.message.path, Some(path.display().to_string()));
        assert_eq!(fs::read(&path).unwrap(), b"\xFF\xFEa\0");
    }

    #[test]
    fn a_log_file_that_cannot_be_read_is_named_in_the_error() {
        // A directory cannot be read as a file.
        let directory = TempDir::new().unwrap();
        let path = directory.path().to_path_buf();
        let error = view_of(&config(path.clone()), None, at(26, 12, 0)).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::ReadLog);
        assert_eq!(error.message.path, Some(path.display().to_string()));
    }

    #[test]
    fn an_appended_entry_is_shown_in_the_view_of_today() {
        let (_directory, path) = log_file();
        let view = add_to(&config(path.clone()), "  Review ", at(26, 10, 0)).unwrap();
        // The file has LF line endings, which the new line follows on any system.
        assert_eq!(
            fs::read_to_string(path).unwrap(),
            format!("{LOG}2026-11-26 10:00: Review\n")
        );
        assert_eq!(view.anchor_date, "2026-11-26");
        assert!(view.follows_today);
        assert_eq!(entries(&view).len(), 3);
        assert_eq!(entries(&view)[2].text, "Review");
        assert_eq!(entries(&view)[2].duration_minutes, Some(45));
    }

    #[test]
    fn today_is_the_virtual_day_of_the_new_entry() {
        let (_directory, path) = log_file();
        let view = add_to(&config(path), "late", at(27, 1, 0)).unwrap();
        assert_eq!(view.anchor_date, "2026-11-26");
        assert_eq!(entries(&view).last().unwrap().time, "01:00");
    }

    #[test]
    fn text_that_cannot_be_an_entry_is_refused_and_nothing_written() {
        let (_directory, path) = log_file();
        for (text, code) in [
            ("   ", Code::AppendEmptyText),
            ("a\nb", Code::AppendLineBreak),
        ] {
            let error = add_to(&config(path.clone()), text, at(26, 10, 0)).unwrap_err();
            assert_eq!(error.kind, CommandErrorKind::Failed, "{text:?}");
            assert_eq!(error.message.code, code);
            assert_eq!(fs::read_to_string(&path).unwrap(), LOG);
        }
    }

    #[test]
    fn a_log_file_that_cannot_be_written_is_named_in_the_error() {
        // The directory of a log file is not created.
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("none/timelog.txt");
        let error = add_to(&config(path.clone()), "a", at(26, 10, 0)).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::AppendNotWritten);
        assert_eq!(error.message.path, Some(path.display().to_string()));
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
        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::LogMissing);
        assert_eq!(error.message.path, Some(path.display().to_string()));
        assert!(!path.exists());
    }

    #[test]
    fn a_log_file_that_cannot_be_opened_is_named_in_the_error() {
        let (_directory, path) = log_file();
        let error = open_log_file(&path, |_| Err("no program".to_string())).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::OpenLog);
        assert_eq!(error.message.path, Some(path.display().to_string()));
        assert_eq!(error.message.detail.as_deref(), Some("no program"));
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
        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::OpenLogPathNotUnicode);
        assert_eq!(error.message.path, Some(path.display().to_string()));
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
        let sent = serde_json::to_value(error).unwrap();
        assert_eq!(sent["kind"], "failed");
        assert_eq!(sent["message"]["code"], "appendEmptyText");
        let maybe = CommandError::maybe_written(MessageView::new(Code::AppendMaybeWritten));
        assert_eq!(serde_json::to_value(maybe).unwrap()["kind"], "maybeWritten");
        let added =
            add_entry_at(&AppState::new(config), "Review", || at(26, 12, 0), read_log).unwrap();
        assert_eq!(
            serde_json::to_value(added).unwrap(),
            serde_json::json!({ "warnings": [] })
        );
    }

    fn denied() -> io::Error {
        io::Error::new(io::ErrorKind::PermissionDenied, "denied")
    }

    #[test]
    fn every_way_to_fail_at_appending_is_told_apart() {
        let path = Path::new("/logs/timelog.txt");
        let failure = |error| append_error(path, error).unwrap_err();

        for error in [
            AppendFileError::Io(denied()),
            AppendFileError::Write {
                error: denied(),
                outcome: WriteOutcome::NothingWritten,
            },
        ] {
            let error = failure(error);
            assert_eq!(error.kind, CommandErrorKind::Failed);
            assert_eq!(error.message.path.as_deref(), path.to_str());
            assert_eq!(error.message.detail.as_deref(), Some("denied"));
            assert_eq!(error.message.code, Code::AppendNotWritten);
        }
        for outcome in [WriteOutcome::Partial, WriteOutcome::Unknown] {
            let error = failure(AppendFileError::Write {
                error: denied(),
                outcome,
            });
            assert_eq!(error.kind, CommandErrorKind::MaybeWritten);
            assert_eq!(error.message.code, Code::AppendMaybeWritten);
            assert_eq!(error.message.path.as_deref(), path.to_str());
            assert_eq!(error.message.detail.as_deref(), Some("denied"));
        }
        // All of it is in the file, which is no failure to add the entry.
        let warning = append_error(path, AppendFileError::NotSynced(denied())).unwrap();
        assert_eq!(warning.code, Code::AppendWrittenNotSynced);
        assert_eq!(warning.path.as_deref(), path.to_str());
        assert_eq!(warning.detail.as_deref(), Some("denied"));
        let error = failure(AppendFileError::Utf16);
        assert_eq!(error.kind, CommandErrorKind::Failed);
        assert_eq!(error.message.code, Code::AppendUtf16);
        assert_eq!(error.message.path, Some(path.display().to_string()));
    }

    #[test]
    fn an_entry_that_was_added_but_not_read_again_is_reported_as_added() {
        let (_directory, path) = log_file();
        let state = AppState::new(config(path.clone()));
        state.with_log(&path, |_| ()).unwrap();
        assert!(state.has_log_cache());
        let added = add_entry_at(&state, "Review", || at(26, 10, 0), |_| Err(denied())).unwrap();

        assert!(!state.has_log_cache());
        assert_eq!(added.warnings[0].code, Code::AppendWrittenNotReread);
        assert_eq!(added.warnings[0].path.as_deref(), path.to_str());
        assert_eq!(added.warnings[0].detail.as_deref(), Some("denied"));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{LOG}2026-11-26 10:00: Review\n")
        );
    }

    #[test]
    fn a_failed_read_back_is_read_again_by_the_next_view() {
        let (_directory, path) = log_file();
        let state = AppState::new(config(path));
        let now = at(26, 10, 0);
        let request = LogViewRequest::default();
        let before = log_view_at(&state, &request, now).unwrap();
        assert_eq!(entries(&before).last().unwrap().text, "Mail");
        add_entry_at(&state, "Review", || now, |_| Err(denied())).unwrap();

        let view = log_view_at(&state, &request, now).unwrap();
        assert_eq!(entries(&view).last().unwrap().text, "Review");
    }
}
