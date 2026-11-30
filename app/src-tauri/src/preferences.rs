//! A dialog edits the settings document it opened. Configuration and append
//! share one lock so an append sees one complete, durably published choice.
use crate::dto::{PreferenceError, PreferenceValues, Preferences};
use crate::settings_store::SettingsDocument;
use crate::state::{AppState, Config, resolve_log_path, with_system_env};
use chrono::NaiveTime;
use std::{io, sync::PoisonError};
use tauri::{AppHandle, State};
use timelog_core::Settings;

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
        }
    }
}

impl PreferenceValues {
    fn into_settings(self) -> Result<Settings, PreferenceError> {
        let midnight = NaiveTime::parse_from_str(&self.virtual_midnight, "%H:%M")
            .map_err(|_| PreferenceError::Validation("virtual-midnight must be HH:MM".into()))?;
        if self.virtual_midnight != midnight.format("%H:%M").to_string() {
            return Err(PreferenceError::Validation(
                "virtual-midnight must be HH:MM".into(),
            ));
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
        })
    }
}

fn inspect(
    session: &mut Session,
    config: &Config,
    document: io::Result<SettingsDocument>,
) -> Preferences {
    session.revision = session.revision.wrapping_add(1);
    session.document = None;
    let mut values = PreferenceValues::from(&config.settings);
    let mut unknown_keys = vec![];
    let mut missing = false;
    let result = document.and_then(|doc| {
        missing = doc.is_missing();
        values = PreferenceValues::from(&doc.settings()?);
        unknown_keys = doc.unknown_keys()?;
        session.document = Some(doc);
        Ok(())
    });
    with_system_env(|env| Preferences {
        revision: session.revision,
        values,
        settings_path: config.settings_path.display().to_string(),
        default_log_path: resolve_log_path(&Settings::default(), env)
            .display()
            .to_string(),
        status: crate::first_start::settings_status(config, env),
        unknown_keys,
        missing,
        document_error: result.err().map(|e| e.to_string()),
    })
}

fn open(state: &AppState) -> Preferences {
    let config = state.lock();
    inspect(
        &mut state
            .preferences
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        &config,
        match &config.settings_error {
            Some(error) => Err(io::Error::other(error.clone())),
            None => SettingsDocument::open(&config.settings_path),
        },
    )
}

fn save(
    state: &AppState,
    revision: u32,
    changes: PreferenceValues,
) -> Result<Preferences, PreferenceError> {
    let mut config = state.lock();
    let mut session = state
        .preferences
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if session.revision != revision || session.document.is_none() {
        return Err(PreferenceError::Conflict(format!(
            "Reload {} before saving",
            config.settings_path.display()
        )));
    }
    let settings = changes.into_settings()?;
    with_system_env(|env| {
        crate::settings_store::ensure_distinct(&config.settings_path, &config.log_path_in(env))?;
        SettingsDocument::save_open(&mut session.document, &settings, env)
    })
    .map_err(|e| match e.kind() {
        io::ErrorKind::AlreadyExists => PreferenceError::Conflict(e.to_string()),
        io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => {
            PreferenceError::Validation(e.to_string())
        }
        _ => PreferenceError::Io(e.to_string()),
    })?;
    config.settings = settings;
    config.settings_error = None;
    config.log_file_unknown = false;
    config.first_start = None;
    state.clear_cache();
    Ok(inspect(
        &mut session,
        &config,
        SettingsDocument::open(&config.settings_path),
    ))
}

fn reload(state: &AppState) -> Preferences {
    let mut config = state.lock();
    let path = config.settings_path.clone();
    let (load, entry, document) = crate::settings_store::read_document(&path);
    *config = Config::from_load(path, load, entry);
    state.clear_cache();
    inspect(
        &mut state
            .preferences
            .lock()
            .unwrap_or_else(PoisonError::into_inner),
        &config,
        document.ok_or_else(|| {
            io::Error::other(
                config
                    .settings_error
                    .as_deref()
                    .unwrap_or("Unreadable settings"),
            )
        }),
    )
}

#[tauri::command(async)]
pub fn get_preferences(state: State<'_, AppState>) -> Preferences {
    open(&state)
}

#[tauri::command(async)]
pub fn save_preferences(
    app: AppHandle,
    state: State<'_, AppState>,
    expected_revision: u32,
    changes: PreferenceValues,
) -> Result<Preferences, PreferenceError> {
    let applied = save(&state, expected_revision, changes)?;
    crate::watch_log_file(&app);
    Ok(applied)
}

#[tauri::command(async)]
pub fn reload_preferences(app: AppHandle, state: State<'_, AppState>) -> Preferences {
    let applied = reload(&state);
    crate::watch_log_file(&app);
    applied
}
#[cfg(test)]
mod tests {
    use super::*;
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
    fn repaired_file_needs_reload_before_the_disabled_editor_can_save() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        fs::write(&path, "log-file = []").unwrap();
        let state = AppState::new(Config::load(path.clone()));
        fs::write(&path, config_for(&dir.path().join("safe.txt"))).unwrap();
        let prefs = open(&state);
        assert!(prefs.document_error.is_some());
        assert!(save(&state, prefs.revision, prefs.values).is_err());
        assert!(state.lock().log_file_unknown);
        assert!(reload(&state).document_error.is_none());
    }

    #[test]
    fn ambiguous_reload_blocks_append_until_a_repaired_document_is_applied() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        let a = dir.path().join("a.txt");
        let b = dir.path().join("b.txt");
        fs::write(&a, "# original A\n").unwrap();
        fs::write(&b, "# original B\n").unwrap();
        fs::write(&path, config_for(&a)).unwrap();
        let state = AppState::new(Config::load(path.clone()));
        fs::write(&path, "log-file = 42\n").unwrap();
        for _ in 0..2 {
            let damaged = reload(&state);
            assert!(damaged.document_error.is_some() && damaged.status.adding_disabled);
            assert!(
                crate::commands::add_entry_at(&state, "blocked", now, timelog_file::read_log)
                    .is_err()
            );
            assert_eq!(fs::read(&a).unwrap(), b"# original A\n");
            assert_eq!(fs::read(&b).unwrap(), b"# original B\n");
        }
        fs::write(&path, config_for(&b)).unwrap();
        let repaired = reload(&state);
        assert_eq!(repaired.status.log_path, b.to_str().unwrap());
        assert!(repaired.document_error.is_none() && !repaired.status.adding_disabled);
        crate::commands::add_entry_at(&state, "only once", now, timelog_file::read_log).unwrap();
        assert_eq!(
            fs::read_to_string(b).unwrap().matches("only once").count(),
            1
        );
        assert_eq!(fs::read(a).unwrap(), b"# original A\n");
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
        let mut prefs = open(&state);
        prefs.values.log_file = Some(b.to_str().unwrap().into());
        save(&state, prefs.revision, prefs.values).unwrap();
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
        let (send, recv) = mpsc::channel();
        state.watch_log(move || {
            let _ = send.send(());
        });
        writeln!(
            fs::OpenOptions::new().append(true).open(&b).unwrap(),
            "2026-11-26 10:00: External B"
        )
        .unwrap();
        recv.recv_timeout(Duration::from_secs(10)).unwrap();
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
        assert!(save(&state, rev, changes.clone()).is_err());
        assert_eq!(state.log_path(), a);
        changes.log_file = Some(b.to_str().unwrap().into());
        let applied = save(&state, rev, changes.clone()).unwrap();
        assert_eq!(state.log_path(), b);
        fs::write(&path, "hours = 7\n").unwrap();
        assert!(matches!(
            save(&state, applied.revision, changes),
            Err(PreferenceError::Conflict(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "hours = 7\n");
    }
}
