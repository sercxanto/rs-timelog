//! A dialog edits the settings document it opened. Configuration and append
//! share one lock so an append sees one complete, durably published choice.
use crate::autostart::{self, ApplyError, Backend};
use crate::dto::{
    AutostartFailure, AutostartStatus, MessageCode as Code, MessageView, PreferenceError,
    PreferenceFailure, PreferenceValues, Preferences,
};
use crate::settings_store::{self, SettingsDocument, SettingsLoad};
use crate::state::{AppState, Config, resolve_archive_dir, resolve_log_path, with_system_env};
use chrono::NaiveTime;
use std::{io, sync::PoisonError};
use tauri::{AppHandle, State};
use timelog_core::{Env, Settings};

#[derive(Default)]
pub(crate) struct Session {
    revision: u32,
    document: Option<SettingsDocument>,
}

impl From<&Settings> for PreferenceValues {
    fn from(s: &Settings) -> Self {
        Self {
            hours: s.hours,
            office_hours: s.office_hours,
            virtual_midnight: s.virtual_midnight.format("%H:%M").to_string(),
            detail_level: s.detail_level.into(),
            log_order: s.log_order.clone(),
            report_style: s.report_style.into(),
            name: s.name.clone(),
            completion: s.completion,
            log_file: s.log_file.as_ref().map(|p| p.display().to_string()),
            language: s.language.clone(),
            autostart: s.autostart,
            close_to_tray: s.close_to_tray,
            archive: s.archive,
            archive_folder: s
                .archive_folder
                .as_ref()
                .map(|folder| folder.display().to_string()),
            archive_months: s.archive_months,
        }
    }
}

impl From<io::Error> for PreferenceError {
    fn from(error: io::Error) -> Self {
        let failure = |code| {
            crate::settings_store::specific_issue(&error)
                .cloned()
                .unwrap_or_else(|| PreferenceFailure {
                    localized: MessageView::new(code).with_detail(&error),
                    message: error.to_string(),
                })
        };
        match error.kind() {
            io::ErrorKind::AlreadyExists => {
                Self::Conflict(Box::new(failure(Code::PreferenceConflict)))
            }
            io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => {
                Self::Validation(Box::new(failure(Code::PreferenceValidation)))
            }
            _ => Self::Io(Box::new(failure(Code::PreferenceIo))),
        }
    }
}

impl PreferenceValues {
    /// The settings these values stand for.
    ///
    /// An empty archive folder means none, as in the settings file. Whether the
    /// folder can be used is not looked at: archiving says so when it runs.
    fn into_settings(self) -> Result<Settings, PreferenceError> {
        let invalid_midnight = || {
            PreferenceError::Validation(Box::new(PreferenceFailure {
                message: "virtual-midnight must be HH:MM".into(),
                localized: MessageView::new(Code::PreferenceInvalidMidnight)
                    .with_field("virtual-midnight"),
            }))
        };
        let midnight = NaiveTime::parse_from_str(&self.virtual_midnight, "%H:%M")
            .map_err(|_| invalid_midnight())?;
        if self.virtual_midnight != midnight.format("%H:%M").to_string() {
            return Err(invalid_midnight());
        }
        if timelog_core::settings::valid_archive_months(self.archive_months).is_none() {
            return Err(PreferenceError::Validation(Box::new(PreferenceFailure {
                message: "archive-months must be a whole number between 1 and 99".into(),
                localized: MessageView::new(Code::PreferenceValidation)
                    .with_field("archive-months")
                    .with_value(self.archive_months.to_string()),
            })));
        }
        Ok(Settings {
            hours: self.hours,
            office_hours: self.office_hours,
            virtual_midnight: midnight,
            detail_level: self.detail_level.into(),
            log_order: self.log_order,
            report_style: self.report_style.into(),
            name: self.name,
            completion: self.completion,
            log_file: self.log_file.map(Into::into),
            language: self.language,
            autostart: self.autostart,
            close_to_tray: self.close_to_tray,
            archive: self.archive,
            archive_folder: self
                .archive_folder
                .filter(|folder| !folder.is_empty())
                .map(Into::into),
            archive_months: self.archive_months,
        })
    }
}

fn preferences(
    revision: u32,
    config: &Config,
    settings: &Settings,
    unknown_keys: Vec<String>,
    backend: Option<&dyn Backend>,
) -> Preferences {
    let values = PreferenceValues::from(settings);
    with_system_env(|env| Preferences {
        default_archive_folder: default_archive_folder(&values, env),
        revision,
        autostart_status: autostart_status(backend),
        unsupported_language: values
            .language
            .as_ref()
            .filter(|language| !matches!(language.as_str(), "en" | "de"))
            .cloned(),
        values,
        settings_path: config.settings_path.display().to_string(),
        default_log_path: resolve_log_path(&Settings::default(), env)
            .display()
            .to_string(),
        status: crate::first_start::settings_status(config, env),
        unknown_keys,
    })
}

/// The archive folder used without a choice of one, for the log file named by
/// `values`, which are the saved settings.
fn default_archive_folder(values: &PreferenceValues, env: &Env) -> String {
    let saved = Settings {
        log_file: values.log_file.as_ref().map(Into::into),
        ..Settings::default()
    };
    let log_path = resolve_log_path(&saved, env);
    // Settings without a folder always resolve.
    resolve_archive_dir(&Settings::default(), &log_path, env)
        .map_or_else(|_| String::new(), |folder| folder.display().to_string())
}

fn autostart_status(backend: Option<&dyn Backend>) -> AutostartStatus {
    match backend.map(Backend::enabled) {
        Some(Ok(true)) => AutostartStatus::Enabled,
        Some(Ok(false)) => AutostartStatus::Disabled,
        Some(Err(error)) => AutostartStatus::Unavailable(
            MessageView::new(Code::AutostartStatusRead).with_detail(error),
        ),
        None => AutostartStatus::Unavailable(MessageView::new(Code::AutostartStatusRead)),
    }
}

fn autostart_failure(
    backend: Option<&dyn Backend>,
    config: &Config,
    session: &Session,
    localized: MessageView,
    message: String,
) -> PreferenceError {
    let status = autostart_status(backend);
    let (load, _) = config.read_settings();
    let saved = match load {
        SettingsLoad::Loaded(settings) => Some(settings.autostart),
        _ => None,
    };
    PreferenceError::Autostart(Box::new(AutostartFailure {
        status,
        saved,
        reload_required: saved.is_none()
            || session
                .document
                .as_ref()
                .is_none_or(|doc| doc.check_current().is_err()),
        localized,
        message,
    }))
}

fn save_config(
    state: &AppState,
    revision: u32,
    changes: PreferenceValues,
    apply_saved_autostart: bool,
    confirm_unrelated: bool,
) -> Result<Preferences, PreferenceError> {
    let mut config = state.lock();
    let mut session = state
        .preferences
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let Some(document) = session
        .document
        .as_ref()
        .filter(|_| config.is_ready() && session.revision == revision)
    else {
        return Err(PreferenceError::Conflict(Box::new(PreferenceFailure {
            message: format!("Reload {} before saving", config.settings_path.display()),
            localized: MessageView::new(Code::PreferenceConflict)
                .with_path(config.settings_path.display()),
        })));
    };
    let settings = changes.into_settings()?;
    if let Some(issue) = config.settings_alias() {
        return Err(PreferenceError::Conflict(Box::new(issue)));
    }
    document.check_current()?;
    with_system_env(|env| check_unrelated_log(&config, &settings, env, confirm_unrelated))?;
    let requested = apply_saved_autostart || settings.autostart != document.settings()?.autostart;
    let mut persist = || {
        with_system_env(|env| {
            crate::settings_store::ensure_distinct(
                &config.settings_path,
                &resolve_log_path(&config.settings, env),
            )?;
            SettingsDocument::save_open(&mut session.document, &settings, env)
        })
    };
    if requested {
        let backend = state.autostart.as_deref();
        let result = match backend {
            Some(backend) => autostart::apply(backend, settings.autostart, persist),
            None => Err(ApplyError::System(io::Error::other(
                "Login startup unavailable",
            ))),
        };
        if let Err(error) = result {
            let localized =
                |code, message: String| (MessageView::new(code).with_detail(&message), message);
            let (localized, message) = match error {
                ApplyError::System(error) => (autostart::change_message(&error), error.to_string()),
                ApplyError::SystemRollback { system, rollback } => localized(
                    Code::AutostartChangeRollback,
                    format!("{system}. {rollback}"),
                ),
                ApplyError::Save(error)
                | ApplyError::RolledBack {
                    save: error,
                    rollback: Ok(()),
                } => {
                    return Err(error.into());
                }
                ApplyError::RolledBack {
                    save,
                    rollback: Err(rollback),
                } => localized(Code::AutostartRollback, format!("{save}. {rollback}")),
            };
            return Err(autostart_failure(
                backend, &config, &session, localized, message,
            ));
        }
    } else {
        persist()?;
    }
    config.settings = settings;
    config.settings_error = None;
    config.first_start = None;
    state.clear_cache();
    session.revision = session.revision.wrapping_add(1);
    Ok(preferences(
        session.revision,
        &config,
        &config.settings,
        vec![],
        state.autostart.as_deref(),
    ))
}

/// Refuses to switch to a log file that looks unrelated to a time log unless
/// that is confirmed. Keeping the log file in use never asks, and neither does
/// a file that cannot be read: using it reports that later.
fn check_unrelated_log(
    config: &Config,
    settings: &Settings,
    env: &Env,
    confirm_unrelated: bool,
) -> Result<(), PreferenceError> {
    let path = resolve_log_path(settings, env);
    // Saving reports a path it refuses more precisely, such as the settings file
    // itself or an invalid name, so a path that cannot be compared is left to it.
    if crate::settings_store::ensure_distinct(&config.settings_path, &path).is_err() {
        return Ok(());
    }
    if confirm_unrelated
        || path == resolve_log_path(&config.settings, env)
        || !timelog_file::is_unrelated_log(&path).unwrap_or(false)
    {
        return Ok(());
    }
    Err(PreferenceError::Validation(Box::new(PreferenceFailure {
        message: format!("{} contains no log entries", path.display()),
        localized: MessageView::new(Code::UnrelatedLogFile).with_path(path.display()),
    })))
}

fn read_preferences_config(state: &AppState, reload: bool) -> Option<Preferences> {
    let mut config = state.lock();
    if !config.is_ready() {
        return None;
    }
    let mut session = state
        .preferences
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let (load, document) = config.read_settings();
    let load = match (load, document) {
        (SettingsLoad::Loaded(settings), Some(document)) => match document.unknown_keys() {
            Ok(unknown_keys) => {
                if reload {
                    config.replace_settings(SettingsLoad::Loaded(settings.clone()));
                    state.clear_cache();
                }
                session.revision = session.revision.wrapping_add(1);
                session.document = Some(document);
                return Some(preferences(
                    session.revision,
                    &config,
                    &settings,
                    unknown_keys,
                    state.autostart.as_deref(),
                ));
            }
            Err(error) => settings_store::read_failure(&config.settings_path, &error),
        },
        (load, _) => load,
    };
    config.replace_settings(load);
    session.document = None;
    state.clear_cache();
    None
}

fn save(
    state: &AppState,
    revision: u32,
    changes: PreferenceValues,
    apply_saved_autostart: bool,
    confirm_unrelated: bool,
    emit: impl Fn(&'static str) + Send + 'static,
) -> Result<Preferences, PreferenceError> {
    let applied = save_config(
        state,
        revision,
        changes,
        apply_saved_autostart,
        confirm_unrelated,
    )?;
    crate::watch_log_events(state, emit);
    Ok(applied)
}

fn read_preferences(
    state: &AppState,
    reload: bool,
    emit: impl Fn(&'static str) + Send + 'static,
) -> Option<Preferences> {
    let applied = read_preferences_config(state, reload);
    if reload || applied.is_none() {
        crate::watch_log_events(state, emit);
    }
    applied
}

#[tauri::command(async)]
pub fn get_preferences(app: AppHandle, state: State<'_, AppState>) -> Option<Preferences> {
    let applied = read_preferences(&state, false, crate::log_change_emitter(&app));
    if applied.is_none() {
        crate::desktop::update_menus(&app);
    }
    applied
}

#[tauri::command(async)]
pub fn save_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
    expected_revision: u32,
    changes: PreferenceValues,
    apply_saved_autostart: Option<bool>,
    confirm_unrelated: Option<bool>,
) -> Result<Preferences, PreferenceError> {
    let applied = save(
        &state,
        expected_revision,
        changes,
        apply_saved_autostart.unwrap_or(false),
        confirm_unrelated.unwrap_or(false),
        crate::log_change_emitter(&app),
    )?;
    crate::desktop::update_menus(&app);
    Ok(applied)
}

#[tauri::command(async)]
pub fn reload_preferences(app: AppHandle, state: State<'_, AppState>) -> Option<Preferences> {
    let applied = read_preferences(&state, true, crate::log_change_emitter(&app));
    crate::desktop::update_menus(&app);
    applied
}
#[cfg(test)]
mod tests {
    use super::*;

    fn open(state: &AppState) -> Preferences {
        read_preferences_config(state, false).unwrap()
    }

    fn save_config(
        state: &AppState,
        revision: u32,
        values: PreferenceValues,
    ) -> Result<Preferences, PreferenceError> {
        super::save_config(state, revision, values, false, false)
    }
    use std::fs;
    use tempfile::TempDir;

    fn now() -> chrono::NaiveDateTime {
        "2026-11-26T12:00:00".parse().unwrap()
    }

    fn config_for(path: &std::path::Path) -> String {
        Settings {
            log_file: Some(path.into()),
            ..Settings::default()
        }
        .to_toml()
        .unwrap()
    }

    #[test]
    fn opening_and_saving_other_preferences_do_not_reconcile_autostart() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "autostart = true\n").unwrap();
        let fake = crate::autostart::tests::Fake::default();
        let mut state = AppState::new(Config::load(path.clone()));
        state.autostart = Some(Box::new(fake.clone()));
        let opened = open(&state);
        assert!(opened.values.autostart);
        assert!(matches!(opened.autostart_status, AutostartStatus::Disabled));
        assert!(fake.state.lock().unwrap().writes.is_empty());

        fake.state.lock().unwrap().fail_read = true;
        let mut draft = opened.values;
        draft.name = "Other preference".into();
        let preferences = super::save_config(&state, opened.revision, draft, false, false).unwrap();
        assert!(matches!(
            preferences.autostart_status,
            AutostartStatus::Unavailable(_)
        ));
        assert!(fake.state.lock().unwrap().writes.is_empty());
        assert!(preferences.values.autostart);
        fake.state.lock().unwrap().fail_read = false;

        let preferences = super::save_config(
            &state,
            preferences.revision,
            preferences.values,
            true,
            false,
        )
        .unwrap();
        assert!(matches!(
            preferences.autostart_status,
            AutostartStatus::Enabled
        ));
        assert_eq!(fake.state.lock().unwrap().writes, [true]);
        assert!(
            fs::read_to_string(path)
                .unwrap()
                .contains("autostart = true")
        );
    }

    #[test]
    fn saving_other_preferences_keeps_the_archive_settings() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let original = "archive = true\narchive-folder = \"/a/old\"\narchive-months = 5\n";
        fs::write(&path, original).unwrap();
        let state = AppState::new(Config::load(path.clone()));
        let opened = open(&state);
        assert!(opened.unknown_keys.is_empty(), "{:?}", opened.unknown_keys);
        // The dialog is given them, and sends them back unchanged.
        assert!(opened.values.archive);
        assert_eq!(opened.values.archive_folder.as_deref(), Some("/a/old"));
        assert_eq!(opened.values.archive_months, 5);
        let mut draft = opened.values;
        draft.name = "Max".into();
        save_config(&state, opened.revision, draft).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(saved.contains(original), "{saved}");
        let kept = state.lock().settings.clone();
        assert!(kept.archive);
        assert_eq!(kept.archive_folder, Some("/a/old".into()));
        assert_eq!(kept.archive_months, 5);
    }

    #[test]
    fn archive_preferences_round_trip() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let log = dir.path().join("logs/timelog.txt");
        fs::write(&path, config_for(&log)).unwrap();
        let state = AppState::new(Config::load(path.clone()));
        let opened = open(&state);
        // Off, two months, no folder: the folder to be used is shown.
        assert!(!opened.values.archive);
        assert_eq!(opened.values.archive_months, 2);
        assert_eq!(opened.values.archive_folder, None);
        assert_eq!(
            opened.default_archive_folder,
            dir.path()
                .join("logs")
                .join("archive")
                .display()
                .to_string()
        );

        let mut draft = opened.values;
        draft.archive = true;
        draft.archive_months = 7;
        draft.archive_folder = Some("~/old-months".into());
        let saved = save_config(&state, opened.revision, draft).unwrap();

        assert!(saved.values.archive);
        assert_eq!(saved.values.archive_months, 7);
        assert_eq!(saved.values.archive_folder.as_deref(), Some("~/old-months"));
        let kept = state.lock().settings.clone();
        assert!(kept.archive);
        assert_eq!(kept.archive_months, 7);
        assert_eq!(kept.archive_folder, Some("~/old-months".into()));
        let file = fs::read_to_string(&path).unwrap();
        assert!(file.contains("archive = true"), "{file}");
        assert!(file.contains("archive-months = 7"), "{file}");
        assert!(file.contains("archive-folder = \"~/old-months\""), "{file}");
        assert!(saved.unknown_keys.is_empty(), "{:?}", saved.unknown_keys);
        // What the dialog gets when it opens again is what it saved.
        let reopened = open(&state);
        assert_eq!(
            reopened.values.archive_folder.as_deref(),
            Some("~/old-months")
        );
        assert_eq!(reopened.values.archive_months, 7);

        // An empty folder is none: the default one is used again.
        let mut draft = reopened.values;
        draft.archive_folder = Some(String::new());
        let saved = save_config(&state, reopened.revision, draft).unwrap();
        assert_eq!(saved.values.archive_folder, None);
        assert_eq!(state.lock().settings.archive_folder, None);
        assert!(
            !fs::read_to_string(&path)
                .unwrap()
                .contains("archive-folder")
        );
    }

    #[test]
    fn archive_months_outside_1_to_99_are_not_saved() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let original = config_for(&dir.path().join("timelog.txt"));
        fs::write(&path, &original).unwrap();
        let state = AppState::new(Config::load(path.clone()));
        for months in [0, 100, u32::MAX] {
            let opened = open(&state);
            let mut draft = opened.values;
            draft.archive_months = months;
            let error = save_config(&state, opened.revision, draft).unwrap_err();
            let json = serde_json::to_value(error).unwrap();
            assert_eq!(json["kind"], "validation", "{months}");
            assert_eq!(json["failure"]["localized"]["code"], "preferenceValidation");
            assert_eq!(json["failure"]["localized"]["field"], "archive-months");
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
        for months in [1, 99] {
            let opened = open(&state);
            let mut draft = opened.values;
            draft.archive_months = months;
            save_config(&state, opened.revision, draft).unwrap();
            assert_eq!(state.lock().settings.archive_months, months);
        }
    }

    #[test]
    fn saving_does_not_look_at_the_archive_folder() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, config_for(&dir.path().join("timelog.txt"))).unwrap();
        let state = AppState::new(Config::load(path.clone()));
        // Relative and not there: archiving reports it when it runs.
        let opened = open(&state);
        let mut draft = opened.values;
        draft.archive = true;
        draft.archive_folder = Some("relative/folder".into());
        save_config(&state, opened.revision, draft).unwrap();
        assert_eq!(
            state.lock().settings.archive_folder,
            Some("relative/folder".into())
        );
        assert!(!dir.path().join("relative").exists());
    }

    #[test]
    fn the_default_archive_folder_is_the_one_of_the_saved_log_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let log = dir.path().join("data").join("gtimelog").join("timelog.txt");
        fs::write(&path, config_for(&log)).unwrap();
        let state = AppState::new(Config::load(path));
        assert_eq!(
            open(&state).default_archive_folder,
            dir.path()
                .join("data")
                .join("gtimelog")
                .join("archive")
                .display()
                .to_string()
        );
    }

    #[test]
    fn failed_restore_after_os_readback_error_reports_the_two_actual_values() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let original = config_for(&dir.path().join("synthetic.txt"));
        fs::write(&path, &original).unwrap();
        let fake = crate::autostart::tests::Fake::default();
        {
            let mut backend = fake.state.lock().unwrap();
            backend.fail_read_after_write = true;
            backend.fail_write = Some(false);
        }
        let mut state = AppState::new(Config::load(path.clone()));
        state.autostart = Some(Box::new(fake.clone()));
        let opened = open(&state);
        let mut draft = opened.values;
        draft.autostart = true;
        let Err(PreferenceError::Autostart(failure)) =
            super::save_config(&state, opened.revision, draft, false, false)
        else {
            panic!("expected a structured rollback error");
        };
        assert_eq!(failure.localized.code, Code::AutostartChangeRollback);
        assert_eq!(failure.saved, Some(false));
        assert!(matches!(failure.status, AutostartStatus::Enabled));
        assert_eq!(fs::read_to_string(path).unwrap(), original);
        assert_eq!(fake.state.lock().unwrap().writes, [true, false]);
    }

    #[cfg(unix)]
    #[test]
    fn toml_write_error_after_system_change_leaves_the_original_settings() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let settings_dir = dir.path().join("config");
        fs::create_dir(&settings_dir).unwrap();
        let path = settings_dir.join("settings.toml");
        let original = config_for(&dir.path().join("synthetic.txt"));
        fs::write(&path, &original).unwrap();
        fs::set_permissions(&settings_dir, fs::Permissions::from_mode(0o500)).unwrap();
        let can_write = tempfile::NamedTempFile::new_in(&settings_dir).is_ok();
        fs::set_permissions(&settings_dir, fs::Permissions::from_mode(0o700)).unwrap();
        if can_write {
            return;
        }
        let fake = crate::autostart::tests::Fake::default();
        let locked = settings_dir.clone();
        {
            let mut fake_state = fake.state.lock().unwrap();
            fake_state.on_write = Some(Box::new(move || {
                fs::set_permissions(locked, fs::Permissions::from_mode(0o500)).unwrap();
            }));
            fake_state.fail_write = Some(false);
        }
        let mut state = AppState::new(Config::load(path.clone()));
        state.autostart = Some(Box::new(fake.clone()));
        let opened = open(&state);
        let mut draft = opened.values;
        draft.autostart = true;
        let result = super::save_config(&state, opened.revision, draft, false, false);
        fs::set_permissions(&settings_dir, fs::Permissions::from_mode(0o700)).unwrap();
        let Err(PreferenceError::Autostart(failure)) = result else {
            panic!("expected a structured rollback error");
        };
        assert_eq!(failure.saved, Some(false));
        assert!(matches!(failure.status, AutostartStatus::Enabled));
        assert!(!failure.reload_required);
        assert_eq!(fs::read_to_string(path).unwrap(), original);
        assert_eq!(fake.state.lock().unwrap().writes, [true, false]);
    }

    #[test]
    fn failed_rollback_reports_disk_and_system_state_and_reopening_can_retry() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "autostart = false\n").unwrap();
        let fake = crate::autostart::tests::Fake::default();
        fake.state.lock().unwrap().fail_write = Some(false);
        let mut state = AppState::new(Config::load(path.clone()));
        state.autostart = Some(Box::new(fake.clone()));
        let opened = open(&state);
        let mut draft = opened.values;
        draft.autostart = true;
        draft.log_file = Some("relative.txt".into());
        let Err(PreferenceError::Autostart(failure)) =
            super::save_config(&state, opened.revision, draft, false, false)
        else {
            panic!("expected a structured rollback error");
        };
        assert_eq!(failure.localized.code, Code::AutostartRollback);
        assert_eq!(failure.saved, Some(false));
        assert!(matches!(failure.status, AutostartStatus::Enabled));
        assert_eq!(fs::read_to_string(&path).unwrap(), "autostart = false\n");
        assert_eq!(fake.state.lock().unwrap().writes, [true, false]);

        let opened = open(&state);
        assert!(matches!(opened.autostart_status, AutostartStatus::Enabled));
        let mut corrected = opened.values;
        corrected.autostart = true;
        super::save_config(&state, opened.revision, corrected, false, false).unwrap();
        assert_eq!(fake.state.lock().unwrap().writes, [true, false]);
        assert!(
            SettingsDocument::open(&path)
                .unwrap()
                .settings()
                .unwrap()
                .autostart
        );
    }

    #[test]
    fn editing_an_invalid_log_path_identifies_the_cause_and_field() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let original = config_for(&dir.path().join("sample.txt"));
        fs::write(&path, &original).unwrap();
        let app = AppState::new(Config::load(path.clone()));
        for (invalid, code) in [
            ("relative.txt".to_owned(), "logPathNotAbsolute"),
            (
                format!("{}\n", dir.path().join("bad.txt").display()),
                "logPathControl",
            ),
            (path.display().to_string(), "settingsLogAlias"),
        ] {
            let opened = open(&app);
            let mut draft = opened.values;
            draft.log_file = Some(invalid);
            let error = save_config(&app, opened.revision, draft).unwrap_err();
            let json = serde_json::to_value(error).unwrap();
            assert_eq!(json["kind"], "validation");
            let message = &json["failure"]["localized"];
            assert_eq!(message["code"], code);
            assert_eq!(message["field"], "log-file");
            assert_eq!(message["path"], path.to_str().unwrap());
            assert!(message["detail"].is_null());
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
    }

    #[test]
    fn settings_diagnostics_identify_the_known_key() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let valid_root_and_nested = format!(
            "{}[legacy]\nlog_file = 'other.txt'\n",
            config_for(&dir.path().join("example.txt"))
        );
        for (contents, field, code, line) in [
            (
                "virtual-midnight = '25:00'\n",
                "virtual-midnight",
                "settingsInvalidField",
                Some(1),
            ),
            ("hours = 'bad'\n", "hours", "settingsInvalidField", Some(1)),
            (
                "log_file = 'other.txt'\n",
                "log_file",
                "settingsLogFileUnclear",
                None,
            ),
            (
                valid_root_and_nested.as_str(),
                "legacy.log_file",
                "settingsLogFileUnclear",
                None,
            ),
            (
                "[legacy]\nlog-file = 'other.txt'\n",
                "legacy.log-file",
                "settingsLogFileUnclear",
                None,
            ),
            (
                "[\"legacy.tools\"]\nlog_file = 'other.txt'\n",
                "\"legacy.tools\".log_file",
                "settingsLogFileUnclear",
                None,
            ),
            (
                "legacy = [{ profiles = [{ log_file = 'other.txt' }] }]\n",
                "legacy[0].profiles[0].log_file",
                "settingsLogFileUnclear",
                None,
            ),
            (
                "[[legacy]]\nname = 'default'\n[[legacy]]\nlog_file = 'other.txt'\n",
                "legacy[1].log_file",
                "settingsLogFileUnclear",
                None,
            ),
            (
                "log-file = []\n",
                "log-file",
                "settingsLogFileUnclear",
                None,
            ),
            (
                "log-file = 'relative.txt'\n",
                "log-file",
                "logPathNotAbsolute",
                None,
            ),
            (
                "log-file = \"bad\\u0000path\"\n",
                "log-file",
                "settingsInvalidField",
                Some(1),
            ),
        ] {
            fs::write(&path, contents).unwrap();
            let app = AppState::new(Config::load(path.clone()));
            let startup = with_system_env(|env| {
                crate::first_start::startup_state(&mut app.lock(), env, || None)
            });
            let startup = serde_json::to_value(startup).unwrap();
            let detail = &startup["error"];
            assert_eq!(detail["code"], code, "{contents}");
            assert_eq!(detail["path"], path.to_str().unwrap());
            assert_eq!(detail["field"], field);
            assert_eq!(detail["line"].as_u64(), line);
            assert_eq!(fs::read_to_string(&path).unwrap(), contents);
        }
    }

    #[test]
    fn old_language_is_reported_and_preserved_until_a_choice_is_made() {
        use crate::dto::LanguageView;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "language = 'old-value'\n").unwrap();
        let app = AppState::new(Config::load(path.clone()));
        let preferences = open(&app);
        assert_eq!(preferences.status.language, LanguageView::En);
        assert_eq!(
            preferences.unsupported_language.as_deref(),
            Some("old-value")
        );

        let mut edited = preferences.values;
        edited.hours = 6.5;
        let saved = save_config(&app, preferences.revision, edited).unwrap();
        assert_eq!(
            SettingsDocument::open(&path)
                .unwrap()
                .settings()
                .unwrap()
                .language
                .as_deref(),
            Some("old-value")
        );
        assert_eq!(saved.unsupported_language.as_deref(), Some("old-value"));

        let mut edited = saved.values;
        edited.language = Some("de".into());
        let saved = save_config(&app, saved.revision, edited).unwrap();
        assert_eq!(saved.status.language, LanguageView::De);
        assert_eq!(saved.unsupported_language, None);
    }

    #[test]
    fn replacing_the_open_document_with_a_directory_or_invalid_bytes_is_a_conflict() {
        for directory in [false, true] {
            let dir = TempDir::new().unwrap();
            let path = dir.path().join("settings.toml");
            let log = dir.path().join("sample.txt");
            fs::write(&path, config_for(&log)).unwrap();
            let state = AppState::new(Config::load(path.clone()));
            let prefs = open(&state);
            if directory {
                fs::remove_file(&path).unwrap();
                fs::create_dir(&path).unwrap();
            } else {
                fs::write(&path, [0xff]).unwrap();
            }
            assert!(matches!(
                save_config(&state, prefs.revision, prefs.values),
                Err(PreferenceError::Conflict(_))
            ));
        }
    }

    #[cfg(unix)]
    #[test]
    fn replacing_the_open_document_with_a_dangling_link_is_a_conflict() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, config_for(&dir.path().join("sample.txt"))).unwrap();
        let state = AppState::new(Config::load(path.clone()));
        let prefs = open(&state);
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(dir.path().join("missing"), &path).unwrap();
        assert!(matches!(
            save_config(&state, prefs.revision, prefs.values),
            Err(PreferenceError::Conflict(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_revision_is_io_and_can_be_retried_when_access_is_restored() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, config_for(&dir.path().join("sample.txt"))).unwrap();
        let state = AppState::new(Config::load(path.clone()));
        let prefs = open(&state);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::File::open(&path).is_ok() {
            return;
        }
        let failed = save_config(&state, prefs.revision, prefs.values.clone());
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(matches!(failed, Err(PreferenceError::Io(_))), "{failed:?}");
        save_config(&state, prefs.revision, prefs.values).unwrap();
    }
    #[test]
    fn invalid_open_and_reload_stop_the_log() {
        let log_bytes = "2026-11-26 08:30: arrived\n";
        for force_reload in [false, true] {
            let dir = TempDir::new().unwrap();
            let state = state_with_log(&dir, "active.txt", log_bytes);
            let log = state.log_path();
            let path = state.lock().settings_path.clone();
            let initial = open(&state);
            state.watch_log(|| {});
            state.with_log(&log, |_| ()).unwrap();
            assert!(state.has_log_cache());
            assert!(state.has_log_watcher());

            fs::write(&path, "hours = 25\n").unwrap();
            assert!(read_preferences(&state, force_reload, |_| {}).is_none());
            assert!(state.lock().settings_error.is_some());
            assert!(!state.has_log_cache());
            assert!(!state.has_log_watcher());
            assert!(matches!(
                save_config(&state, initial.revision, initial.values),
                Err(PreferenceError::Conflict(_))
            ));
            assert!(crate::input::suggestions(&state, "Review").is_err());
            assert!(
                crate::commands::open_active_log(&state, |_| { panic!("opened the old log") })
                    .is_err()
            );
            assert_eq!(fs::read_to_string(path).unwrap(), "hours = 25\n");
            assert_eq!(fs::read_to_string(log).unwrap(), log_bytes);
        }
    }

    #[test]
    fn recovery_refuses_known_log_alias() {
        // The log contents are also valid TOML. Reject the alias before parsing them.
        let log_bytes = "# synthetic log\n";
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "active.txt", log_bytes);
        let log = state.log_path();
        let path = state.lock().settings_path.clone();
        fs::remove_file(&path).unwrap();
        fs::hard_link(&log, &path).unwrap();

        assert!(read_preferences(&state, false, |_| {}).is_none());
        let error = crate::commands::open_recovery_settings(&state, |_| {
            panic!("opened the log through the settings alias")
        })
        .unwrap_err();
        assert_eq!(error.localized.code, Code::SettingsLogAlias);

        with_system_env(|env| {
            let retry = crate::commands::retry_config(&state, env, || panic!("import"));
            assert!(
                matches!(retry, crate::dto::StartupState::Recovery { error, .. }
                if error.code == Code::SettingsLogAlias)
            );
        });
        let error = crate::commands::open_recovery_settings(&state, |_| {
            panic!("opened the log through the settings alias after retry")
        })
        .unwrap_err();
        assert_eq!(error.localized.code, Code::SettingsLogAlias);
        assert_eq!(fs::read_to_string(log).unwrap(), log_bytes);
        assert_eq!(fs::read_to_string(path).unwrap(), log_bytes);
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_old_log_does_not_prevent_repair() {
        use std::os::unix::fs::PermissionsExt;

        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "active.txt", "# synthetic log\n");
        let log = state.log_path();
        let path = state.lock().settings_path.clone();
        fs::set_permissions(&log, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::File::open(&log).is_ok() {
            return; // A privileged process can bypass file permissions.
        }
        assert!(read_preferences(&state, false, |_| {}).is_some());
        fs::write(&path, "hours = 25\n").unwrap();
        assert!(read_preferences(&state, false, |_| {}).is_none());
        crate::commands::open_recovery_settings(&state, |opened| {
            assert_eq!(opened, path.to_str().unwrap());
            Ok(())
        })
        .unwrap();
        let repaired = dir.path().join("repaired.txt");
        fs::write(&path, config_for(&repaired)).unwrap();
        with_system_env(|env| {
            let startup = crate::commands::retry_config(&state, env, || panic!("import"));
            assert!(matches!(startup, crate::dto::StartupState::Ready { .. }));
        });
        assert_eq!(state.log_path(), repaired);
    }

    #[test]
    fn a_log_alias_created_during_editing_is_reported_as_a_save_conflict() {
        let bytes = "2026-11-26 08:30: arrived\n";
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "active.txt", bytes);
        let opened = open(&state);
        let path = state.lock().settings_path.clone();
        let log = state.log_path();
        fs::remove_file(&path).unwrap();
        fs::hard_link(&log, &path).unwrap();

        let error = save_config(&state, opened.revision, opened.values).unwrap_err();
        let PreferenceError::Conflict(failure) = error else {
            panic!("expected a conflict, got {error:?}");
        };
        assert_eq!(failure.localized.code, Code::SettingsLogAlias);
        assert_eq!(fs::read_to_string(path).unwrap(), bytes);
        assert_eq!(fs::read_to_string(log).unwrap(), bytes);
    }

    #[test]
    fn deleted_settings_require_reload_before_first_start() {
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "active.txt", "# synthetic log\n");
        let path = state.lock().settings_path.clone();
        let initial = open(&state);
        fs::remove_file(&path).unwrap();

        assert!(matches!(
            save_config(&state, initial.revision, initial.values),
            Err(PreferenceError::Conflict(_))
        ));
        assert!(state.lock().is_ready());
        assert!(read_preferences(&state, true, |_| {}).is_none());
        assert!(state.lock().active_log_path().is_err());
        let startup = with_system_env(|env| {
            crate::first_start::startup_state(&mut state.lock(), env, || None)
        });
        assert!(matches!(
            startup,
            crate::dto::StartupState::FirstStart { .. }
        ));
        assert!(!path.exists());
    }

    #[test]
    fn reopens_a_partial_settings_file_with_the_saved_language_view_and_targets() {
        use crate::{commands, dto::*, input};
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let log = dir.path().join("work.txt");
        fs::write(
            &log,
            "2026-11-26 08:00: arrived\n2026-11-26 09:00: Review\n",
        )
        .unwrap();
        let log_setting = toml_edit::Value::from(log.to_str().unwrap());
        fs::write(&path, format!("hours = 6.5\nlog-file = {log_setting}\n")).unwrap();

        let state = AppState::new(Config::load(path.clone()));
        let mut prefs = open(&state);
        assert_eq!(prefs.values.hours, 6.5);
        assert_eq!(prefs.values.office_hours, 9.0);
        assert_eq!(prefs.values.virtual_midnight, "02:00");
        assert_eq!(prefs.values.detail_level, DetailLevelView::Chronological);
        prefs.values.hours = 0.0;
        prefs.values.office_hours = 0.0;
        prefs.values.detail_level = DetailLevelView::Grouped;
        prefs.values.language = Some("de".into());
        let saved = save_config(&state, prefs.revision, prefs.values).unwrap();

        let restarted = AppState::new(Config::load(path));
        let startup = with_system_env(|env| {
            crate::first_start::startup_state(&mut restarted.lock(), env, || {
                panic!("existing TOML must not trigger the first-start import")
            })
        });
        assert!(
            matches!(startup, StartupState::Ready { settings } if settings.language == LanguageView::De)
        );
        let request = LogViewRequest {
            refresh: true,
            ..Default::default()
        };
        for app in [&state, &restarted] {
            let view = commands::log_view_at(app, &request, now()).unwrap();
            assert_eq!(view.detail, DetailLevelView::Grouped);
            let footer = input::footer_at(app, &view.anchor_date, "", now()).unwrap();
            assert!(footer.time_left.is_none());
            assert!(footer.at_office.is_none());
        }
        let reopened = open(&restarted);
        assert_eq!(
            serde_json::to_value(reopened.values).unwrap(),
            serde_json::to_value(saved.values).unwrap()
        );
    }

    #[test]
    fn commands_and_watcher_follow_the_new_log_in_its_own_directory() {
        use crate::{commands, dto::*, input, report};
        use std::{io::Write, sync::mpsc, time::Duration};
        let dir = TempDir::new().unwrap();
        let other = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let a = dir.path().join("a.txt");
        let b = other.path().join("b.txt");
        let old = "2026-11-26 08:30: arrive A\n2026-11-26 09:00: Activity A\n";
        fs::write(&a, old).unwrap();
        fs::write(
            &b,
            "2026-11-26 08:00: arrive B\n2026-11-26 09:00: Activity B\n",
        )
        .unwrap();
        fs::write(&path, config_for(&a)).unwrap();
        let state = AppState::new(Config::load(path));
        let view = || {
            commands::log_view_at(
                &state,
                &LogViewRequest {
                    refresh: true,
                    ..Default::default()
                },
                now(),
            )
            .unwrap()
        };
        assert_eq!(view().log_path, a.to_str().unwrap());
        assert_eq!(
            input::suggestions(&state, "Activity").unwrap()[0].text,
            "Activity A"
        );
        let (old_send, old_events) = mpsc::channel();
        let mut prefs = read_preferences(&state, true, move |event| {
            let _ = old_send.send(event);
        })
        .unwrap();
        fs::write(&a, old).unwrap();
        assert_eq!(
            old_events.recv_timeout(Duration::from_secs(10)).unwrap(),
            "log-changed"
        );
        let (send, recv) = mpsc::channel();
        prefs.values.log_file = Some(b.to_str().unwrap().into());
        save(
            &state,
            prefs.revision,
            prefs.values,
            false,
            false,
            move |event| {
                let _ = send.send(event);
            },
        )
        .unwrap();
        // Drain duplicate notifications queued by a platform watcher.
        while old_events.try_recv().is_ok() {}
        assert_eq!(
            old_events.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        );
        assert_eq!(view().log_path, b.to_str().unwrap());
        assert_eq!(
            input::suggestions(&state, "Activity").unwrap()[0].text,
            "Activity B"
        );
        assert_eq!(
            input::history_step(&state, "Activity", 0, 1)
                .unwrap()
                .text
                .as_deref(),
            Some("Activity B")
        );
        assert_eq!(
            input::footer_at(&state, "2026-11-26", "", now())
                .unwrap()
                .day
                .work_minutes,
            60
        );
        let req = ReportRequest {
            range: ReportRangeView::Period {
                period: PeriodView::Day,
                date: None,
            },
            style: None,
        };
        assert!(
            report::report_at(&state, req, now())
                .unwrap()
                .text
                .contains("Activity B")
        );
        commands::open_log_file(&state.log_path(), |file| {
            assert_eq!(file, b.to_str().unwrap());
            Ok(())
        })
        .unwrap();
        assert!(
            report::export_report(&state, Some(b.clone()), "export")
                .unwrap_err()
                .message
                .contains("log file")
        );

        writeln!(
            fs::OpenOptions::new().append(true).open(&b).unwrap(),
            "2026-11-26 10:00: External B"
        )
        .unwrap();
        assert_eq!(
            recv.recv_timeout(Duration::from_secs(10)).unwrap(),
            "log-changed"
        );
        view();
        assert_eq!(
            input::suggestions(&state, "External").unwrap()[0].text,
            "External B"
        );
        commands::add_entry_at(&state, "append B", now, timelog_file::read_log).unwrap();
        assert_eq!(fs::read_to_string(a).unwrap(), old);
        assert_eq!(
            fs::read_to_string(b).unwrap().matches("append B").count(),
            1
        );
    }

    #[test]
    fn switches_logs_only_after_a_valid_save_and_rejects_external_changes() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        fs::write(
            &path,
            Settings {
                log_file: Some(a.clone()),
                ..Settings::default()
            }
            .to_toml()
            .unwrap(),
        )
        .unwrap();
        let state = AppState::new(Config::load(path.clone()));
        let opened = open(&state);
        let rev = opened.revision;
        let mut changes = opened.values;
        changes.log_file = Some("relative".into());
        assert!(save_config(&state, rev, changes.clone()).is_err());
        assert_eq!(state.log_path(), a);
        changes.log_file = Some(b.to_str().unwrap().into());
        let applied = save_config(&state, rev, changes.clone()).unwrap();
        assert_eq!(state.log_path(), b);
        fs::write(&path, "hours = 7\n").unwrap();
        assert!(matches!(
            save_config(&state, applied.revision, changes),
            Err(PreferenceError::Conflict(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "hours = 7\n");
    }

    /// A state whose settings name the log file `log`, which holds `content`.
    fn state_with_log(dir: &TempDir, log: &str, content: &str) -> AppState {
        let path = dir.path().join("settings.toml");
        let log = dir.path().join(log);
        fs::write(&log, content).unwrap();
        fs::write(&path, config_for(&log)).unwrap();
        AppState::new(Config::load(path))
    }

    fn unrelated_refusal(result: Result<Preferences, PreferenceError>) -> MessageView {
        match result {
            Err(PreferenceError::Validation(failure))
                if failure.localized.code == Code::UnrelatedLogFile =>
            {
                failure.localized
            }
            other => panic!("not refused as unrelated: {other:?}"),
        }
    }

    #[test]
    fn changing_to_an_unrelated_file_needs_confirmation() {
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "a.txt", "");
        let shopping = dir.path().join("shopping.txt");
        fs::write(&shopping, "milk\n").unwrap();
        let settings = fs::read_to_string(dir.path().join("settings.toml")).unwrap();
        let opened = open(&state);
        let mut changes = opened.values;
        changes.log_file = Some(shopping.to_str().unwrap().into());

        let refusal = unrelated_refusal(save_config(&state, opened.revision, changes.clone()));

        assert_eq!(refusal.path, Some(shopping.display().to_string()));
        assert_eq!(
            fs::read_to_string(dir.path().join("settings.toml")).unwrap(),
            settings
        );
        assert_eq!(state.log_path(), dir.path().join("a.txt"));
        // The dialog can confirm without reloading.
        super::save_config(&state, opened.revision, changes, false, true).unwrap();
        assert_eq!(state.log_path(), shopping);
        assert_eq!(fs::read_to_string(&shopping).unwrap(), "milk\n");
    }

    #[test]
    fn a_confirmed_unrelated_file_is_saved() {
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "a.txt", "");
        let shopping = dir.path().join("shopping.txt");
        fs::write(&shopping, "milk\n").unwrap();
        let opened = open(&state);
        let mut changes = opened.values;
        changes.log_file = Some(shopping.to_str().unwrap().into());

        let saved = super::save_config(&state, opened.revision, changes, false, true).unwrap();

        assert_eq!(
            saved.values.log_file,
            Some(shopping.to_str().unwrap().into())
        );
        assert_eq!(state.log_path(), shopping);
    }

    #[test]
    fn saving_other_values_with_an_unrelated_log_does_not_ask() {
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "shopping.txt", "milk\n");
        let opened = open(&state);
        let mut changes = opened.values;
        changes.hours = 7.0;

        let saved = save_config(&state, opened.revision, changes).unwrap();

        assert_eq!(saved.values.hours, 7.0);
    }

    #[test]
    fn returning_to_an_unrelated_default_log_asks() {
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "a.txt", "");
        let home = dir.path().join("home");
        let default = home
            .join(".local")
            .join("share")
            .join("gtimelog")
            .join("timelog.txt");
        fs::create_dir_all(default.parent().unwrap()).unwrap();
        fs::write(&default, "milk\n").unwrap();
        let env = Env {
            var: &|_| None,
            home: &home,
            is_dir: &std::path::Path::is_dir,
        };
        let back = Settings {
            log_file: None,
            ..Settings::default()
        };

        let refusal = check_unrelated_log(&state.lock(), &back, &env, false).unwrap_err();
        let PreferenceError::Validation(failure) = refusal else {
            panic!("not a validation failure");
        };
        assert_eq!(failure.localized.code, Code::UnrelatedLogFile);
        assert_eq!(failure.localized.path, Some(default.display().to_string()));
        check_unrelated_log(&state.lock(), &back, &env, true).unwrap();
    }

    #[test]
    fn a_tilde_path_to_the_current_unrelated_log_does_not_ask() {
        let dir = TempDir::new().unwrap();
        let home = dir.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(home.join("shopping.txt"), "milk\n").unwrap();
        fs::write(&path, config_for(&home.join("shopping.txt"))).unwrap();
        let state = AppState::new(Config::load(path));
        let env = Env {
            var: &|_| None,
            home: &home,
            is_dir: &std::path::Path::is_dir,
        };
        let tilde = Settings {
            log_file: Some("~/shopping.txt".into()),
            ..Settings::default()
        };

        check_unrelated_log(&state.lock(), &tilde, &env, false).unwrap();
    }

    #[test]
    fn a_path_the_check_cannot_compare_is_left_to_saving() {
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "a.txt", "");
        // Below a file: comparing it fails with another error than NotFound.
        // On Windows, a name with a line break fails the same way.
        let below_file = Settings {
            log_file: Some(dir.path().join("a.txt").join("child.txt")),
            ..Settings::default()
        };

        let checked =
            with_system_env(|env| check_unrelated_log(&state.lock(), &below_file, env, false));

        assert!(checked.is_ok(), "{checked:?}");
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_new_log_does_not_ask() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let state = state_with_log(&dir, "a.txt", "");
        let locked = dir.path().join("locked.txt");
        fs::write(&locked, "milk\n").unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let opened = open(&state);
        let mut changes = opened.values;
        changes.log_file = Some(locked.to_str().unwrap().into());

        // Root reads it anyway: then there is nothing to test.
        if fs::File::open(&locked).is_ok() {
            return;
        }

        // Saving reports the file as it did before, without asking.
        if let Err(PreferenceError::Validation(failure)) =
            save_config(&state, opened.revision, changes)
        {
            assert_ne!(failure.localized.code, Code::UnrelatedLogFile);
        }
    }
}
