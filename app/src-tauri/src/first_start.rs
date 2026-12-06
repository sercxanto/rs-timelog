//! The first start of the app, when there is no settings file yet.
//!
//! The user chooses the log file, and the settings of gtimelog are taken over
//! once. The settings file is written only when the user confirms, and a log
//! file that is there is never changed.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use timelog_core::{
    Env, GtimelogValues, RC_FILE_NAME, Settings, default_new_log_path, format_hhmm, gtimelog_dirs,
    known_log_locations, parse_gtimelogrc,
};
use timelog_file::create_log_file;

use crate::dto::{
    CommandError, FirstStartChoice, FirstStartInfo, ImportSourceView, MessageCode as Code,
    MessageView, SettingsStatusView, StartupState,
};
use crate::settings_store::{self, SettingsLoad};
use crate::state::Config;

/// How the app starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupKind {
    FirstStart,
    Ready,
}

/// Where the settings of the first start come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportSource {
    /// The GSettings of gtimelog.
    GSettings,
    /// The old settings file of gtimelog at this path.
    Gtimelogrc(PathBuf),
    /// Nothing of gtimelog was found.
    Defaults,
}

/// How the app starts after reading the settings file gave `load`.
pub fn startup_state_for(load: &SettingsLoad) -> StartupKind {
    match load {
        SettingsLoad::Missing => StartupKind::FirstStart,
        // An invalid file is the user's to repair, not to be replaced.
        SettingsLoad::Loaded(_) | SettingsLoad::Invalid(_) => StartupKind::Ready,
    }
}

/// The settings of gtimelog: those of `gsettings` if there are any, else those
/// of the file at `rc_path` as `read` returns it, else none.
pub fn detect_import(
    gsettings: Option<GtimelogValues>,
    rc_path: &Path,
    read: &dyn Fn(&Path) -> Option<String>,
) -> (ImportSource, GtimelogValues) {
    if let Some(values) = gsettings {
        return (ImportSource::GSettings, values);
    }
    match read(rc_path) {
        Some(text) => (
            ImportSource::Gtimelogrc(rc_path.to_path_buf()),
            parse_gtimelogrc(&text),
        ),
        None => (ImportSource::Defaults, GtimelogValues::default()),
    }
}

/// What the dialog shows. Of the `candidates` those that `exists` finds are
/// offered. `applied` names the settings taken from `source`, and `preview` are
/// the settings with them.
pub fn first_start_info(
    candidates: &[PathBuf],
    exists: &dyn Fn(&Path) -> bool,
    default_new: PathBuf,
    source: ImportSource,
    applied: Vec<&'static str>,
    preview: &Settings,
    language: timelog_core::Language,
) -> FirstStartInfo {
    // For display; `complete` refuses a path that this changes.
    let shown = |path: &Path| path.to_string_lossy().into_owned();
    let (import_source, import_path) = match source {
        ImportSource::GSettings => (ImportSourceView::GSettings, None),
        ImportSource::Gtimelogrc(path) => (ImportSourceView::Gtimelogrc, Some(shown(&path))),
        ImportSource::Defaults => (ImportSourceView::Defaults, None),
    };
    FirstStartInfo {
        language: language.into(),
        candidates: candidates
            .iter()
            .filter(|path| exists(path))
            .map(|path| shown(path))
            .collect(),
        default_new_path: shown(&default_new),
        import_source,
        import_path,
        imported_keys: applied.into_iter().map(String::from).collect(),
        hours: preview.hours,
        office_hours: preview.office_hours,
        virtual_midnight: format_hhmm(preview.virtual_midnight),
    }
}

/// What the user interface is to show. In a first start, `gsettings` is asked
/// for the settings of gtimelog, and what is found is kept in `config` for
/// [`complete`].
pub fn startup_state(
    config: &mut Config,
    env: &Env,
    gsettings: impl FnOnce() -> Option<GtimelogValues>,
) -> StartupState {
    if config.first_start.is_some() {
        // A settings file may have appeared meanwhile.
        *config = Config::load(config.settings_path.clone());
    }
    if config.first_start.is_none() {
        return StartupState::Ready {
            settings: settings_status(config, env),
        };
    }
    let rc_path = gtimelog_dirs(env).config_dir.join(RC_FILE_NAME);
    let (source, values) = detect_import(gsettings(), &rc_path, &read_rc);
    let mut preview = Settings::default();
    let applied = values.apply_to(&mut preview);
    let info = first_start_info(
        &known_log_locations(env),
        &Path::is_file,
        default_new_log_path(env),
        source,
        applied,
        &preview,
        config.language(),
    );
    config.first_start = Some(values);
    StartupState::FirstStart { info }
}

/// What the main window says about the settings of `config`.
pub(crate) fn settings_status(config: &Config, env: &Env) -> SettingsStatusView {
    SettingsStatusView {
        language: config.language().into(),
        error: config
            .settings_error
            .as_ref()
            .map(|issue| issue.message.clone()),
        error_message: config
            .settings_error
            .as_ref()
            .map(|issue| issue.localized.clone()),
        adding_disabled: config.log_file_unknown,
        log_path: config.log_path_in(env).display().to_string(),
    }
}

/// Ends the first start: creates the log file if asked to and saves the
/// settings with it.
///
/// # Errors
///
/// Fails if this is no first start, if there is a settings file by now, if the
/// chosen log file cannot be used or if the settings cannot be saved. The first
/// start then still has to be completed.
pub fn complete(
    config: &mut Config,
    env: &Env,
    choice: &FirstStartChoice,
    confirm_unrelated: bool,
) -> Result<(), CommandError> {
    let Some(import) = &config.first_start else {
        return Err(CommandError::io(
            "The first start has already been completed",
            MessageView::new(Code::FirstStartAlreadyCompleted),
        ));
    };
    let settings_path = &config.settings_path;
    // It may have appeared since the dialog opened.
    if startup_state_for(&settings_store::load(settings_path)) == StartupKind::Ready {
        return Err(CommandError::io(
            format!(
                "There is a settings file now, which is left as it is: {} \
             (restart rs-timelog to use it)",
                settings_path.display()
            ),
            MessageView::new(Code::FirstStartSettingsAppeared).with_path(settings_path.display()),
        ));
    }
    let document = settings_store::SettingsDocument::open(settings_path).map_err(|e| {
        CommandError::io(
            e.to_string(),
            settings_command_message(&e, Code::FirstStartOpenSettings, settings_path),
        )
    })?;
    if !document.is_missing() {
        return Err(CommandError::io(
            "Settings appeared; reload settings",
            MessageView::new(Code::FirstStartSettingsAppeared).with_path(settings_path.display()),
        ));
    }
    let log_file = match choice {
        FirstStartChoice::UseExisting { path } => {
            let path = chosen_path(path, env)?;
            require_file(&path)?;
            if !confirm_unrelated && is_unrelated(&path)? {
                return Err(CommandError::io(
                    format!("{} contains no log entries", path.display()),
                    MessageView::new(Code::UnrelatedLogFile).with_path(path.display()),
                ));
            }
            path
        }
        FirstStartChoice::CreateNew { path } => {
            let path = chosen_path(path, env)?;
            settings_store::ensure_distinct(settings_path, &path).map_err(|e| {
                CommandError::io(
                    format!("Could not create log file {}: {e}", path.display()),
                    settings_command_message(&e, Code::FirstStartCreateLog, &path),
                )
            })?;
            create_unless_there(&path)?;
            path
        }
    };
    let mut settings = Settings::default();
    import.apply_to(&mut settings);
    settings.log_file = Some(log_file);
    document.save(&settings, env).map_err(|error| {
        CommandError::io(
            format!(
                "Could not save the settings to {}: {error}",
                settings_path.display()
            ),
            settings_command_message(&error, Code::FirstStartSaveSettings, settings_path),
        )
    })?;
    config.settings = settings;
    config.first_start = None;
    Ok(())
}

fn settings_command_message(error: &io::Error, fallback: Code, path: &Path) -> MessageView {
    settings_store::specific_issue(error).map_or_else(
        || {
            MessageView::new(fallback)
                .with_path(path.display())
                .with_detail(error)
        },
        |issue| issue.localized.clone(),
    )
}

/// The text of `gtimelogrc`, if there is a file that can be read.
fn read_rc(path: &Path) -> Option<String> {
    // Bytes that are not UTF-8, say in the name, must not hide the other values.
    fs::read(path)
        .ok()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The path the text `chosen` in the dialog stands for, if the settings can
/// hold it as it is.
fn chosen_path(chosen: &str, env: &Env) -> Result<PathBuf, CommandError> {
    // The user interface gets paths as text, with what is not Unicode replaced.
    // Such a text names another file than the one offered.
    if known_log_locations(env)
        .iter()
        .any(|path| path.to_str().is_none() && path.to_string_lossy() == chosen)
    {
        return Err(CommandError::io(
            format!("The path of the log file is not valid Unicode and cannot be saved: {chosen}"),
            MessageView::new(Code::FirstStartPathNotUnicode)
                .with_field("log-file")
                .with_path(chosen),
        ));
    }
    let path = PathBuf::from(chosen);
    // A relative path would depend on where the app is started from.
    if !path.is_absolute() {
        return Err(CommandError::io(
            format!("Not an absolute path: {chosen:?}"),
            MessageView::new(Code::FirstStartNotAbsolute)
                .with_field("log-file")
                .with_path(chosen),
        ));
    }
    timelog_core::settings::resolve_override(&path, env.home).map_err(|error| {
        let issue = settings_store::log_path_issue(error, &path, None);
        CommandError::io(issue.message, issue.localized)
    })?;
    Ok(path)
}

/// Whether the file at `path` looks unrelated to a time log, see
/// [`timelog_file::is_unrelated_log`].
fn is_unrelated(path: &Path) -> Result<bool, CommandError> {
    timelog_file::is_unrelated_log(path).map_err(|error| {
        CommandError::io(
            format!("Could not use log file {}: {error}", path.display()),
            MessageView::new(Code::FirstStartUseLog)
                .with_path(path.display())
                .with_detail(error),
        )
    })
}

fn require_file(path: &Path) -> Result<(), CommandError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(CommandError::io(
            format!("Could not use log file {}: not a file", path.display()),
            MessageView::new(Code::FirstStartNotFile).with_path(path.display()),
        )),
        Err(error) => Err(CommandError::io(
            format!("Could not use log file {}: {error}", path.display()),
            MessageView::new(Code::FirstStartUseLog)
                .with_path(path.display())
                .with_detail(error),
        )),
    }
}

/// Creates the log file. A file that is there already is kept as it is.
fn create_unless_there(path: &Path) -> Result<(), CommandError> {
    match create_log_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.is_file() => Ok(()),
        Err(error) => Err(CommandError::io(
            format!("Could not create log file {}: {error}", path.display()),
            MessageView::new(Code::FirstStartCreateLog)
                .with_path(path.display())
                .with_detail(error),
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::ffi::OsString;

    use chrono::NaiveTime;
    use tempfile::TempDir;
    use timelog_core::DetailLevel;

    use super::*;
    use crate::dto::CommandErrorKind;

    const LOG: &str = "2026-11-26 08:30: arrived\r\n2026-11-26 09:15: Mail";

    const RC: &str = "[gtimelog]\nhours = 7.5\nvirtual_midnight = 03:30\n";

    fn hm(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    /// Values as GSettings could give them.
    fn from_gsettings() -> GtimelogValues {
        GtimelogValues {
            hours: Some(6.0),
            office_hours: Some(6.5),
            virtual_midnight: Some(hm(4, 15)),
            detail_level: Some(DetailLevel::Grouped),
            name: Some("Zoë".to_string()),
            ..GtimelogValues::default()
        }
    }

    /// A temporary directory standing for the system: it holds the home
    /// directory and the settings file of rs-timelog.
    struct System(TempDir);

    impl System {
        fn new() -> Self {
            Self(TempDir::new().unwrap())
        }

        fn path(&self, relative: &str) -> PathBuf {
            // Joined part by part, to get the separators of the system.
            let root = self.0.path().to_path_buf();
            relative.split('/').fold(root, |path, part| path.join(part))
        }

        /// Writes a file along with the directories it needs.
        fn write(&self, relative: &str, content: &str) -> PathBuf {
            let path = self.path(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
            path
        }

        /// The configuration the app starts with.
        fn config(&self) -> Config {
            Config::load(self.path("config/settings.toml"))
        }

        /// Calls `f` with the home directory and no environment variables.
        fn env<T>(&self, f: impl FnOnce(&Env) -> T) -> T {
            self.env_with(&[], f)
        }

        /// Calls `f` with the home directory and the environment variables
        /// `vars`.
        fn env_with<T>(&self, vars: &[(&str, &str)], f: impl FnOnce(&Env) -> T) -> T {
            f(&Env {
                var: &|name| {
                    vars.iter()
                        .find(|(known, _)| *known == name)
                        .map(|(_, value)| OsString::from(value))
                },
                home: &self.path("home"),
                is_dir: &Path::is_dir,
            })
        }

        /// Where a new log file goes without `~/.gtimelog` and variables.
        fn default_log(&self) -> PathBuf {
            self.path("home/.local/share/gtimelog/timelog.txt")
        }

        /// The dialog of a first start, with `gsettings` as found there.
        fn first_start(
            &self,
            config: &mut Config,
            gsettings: Option<GtimelogValues>,
        ) -> FirstStartInfo {
            self.first_start_with(&[], config, gsettings)
        }

        /// [`Self::first_start`] with the environment variables `vars`.
        fn first_start_with(
            &self,
            vars: &[(&str, &str)],
            config: &mut Config,
            gsettings: Option<GtimelogValues>,
        ) -> FirstStartInfo {
            match self.env_with(vars, |env| startup_state(config, env, || gsettings)) {
                StartupState::FirstStart { info } => info,
                StartupState::Ready { .. } => panic!("not a first start"),
            }
        }

        /// What the main window is told about the settings if they are fine, or
        /// `error` is why they are not, with the default log file.
        fn settings_status(
            &self,
            error: Option<&str>,
            adding_disabled: bool,
        ) -> SettingsStatusView {
            SettingsStatusView {
                language: timelog_core::Language::resolve(
                    None,
                    crate::locale::desktop_locale().as_deref(),
                )
                .into(),
                error: error.map(String::from),
                error_message: None,
                adding_disabled,
                log_path: self.default_log().display().to_string(),
            }
        }

        /// The startup state of an app that must not ask GSettings.
        fn state_without_gsettings(&self, config: &mut Config) -> StartupState {
            self.env(|env| startup_state(config, env, || panic!("GSettings was asked")))
        }

        fn complete(
            &self,
            config: &mut Config,
            choice: &FirstStartChoice,
        ) -> Result<(), CommandError> {
            self.complete_with(config, choice, false)
        }

        /// [`Self::complete`], with an unrelated file confirmed or not.
        fn complete_with(
            &self,
            config: &mut Config,
            choice: &FirstStartChoice,
            confirm_unrelated: bool,
        ) -> Result<(), CommandError> {
            self.env(|env| complete(config, env, choice, confirm_unrelated))
        }

        /// Everything below the directory, to see that nothing has appeared.
        fn tree(&self) -> Vec<PathBuf> {
            let mut found = Vec::new();
            let mut open = vec![self.0.path().to_path_buf()];
            while let Some(directory) = open.pop() {
                for entry in fs::read_dir(directory).unwrap() {
                    let entry = entry.unwrap();
                    if entry.file_type().unwrap().is_dir() {
                        open.push(entry.path());
                    }
                    found.push(entry.path());
                }
            }
            found.sort();
            found
        }
    }

    fn text(path: &Path) -> String {
        path.to_str().unwrap().to_string()
    }

    fn use_existing(path: &Path) -> FirstStartChoice {
        FirstStartChoice::UseExisting { path: text(path) }
    }

    fn create_new(path: &Path) -> FirstStartChoice {
        FirstStartChoice::CreateNew { path: text(path) }
    }

    /// The settings the file of `config` holds.
    fn saved(config: &Config) -> Settings {
        match settings_store::load(&config.settings_path) {
            SettingsLoad::Loaded(settings) => settings,
            other => panic!("no saved settings: {other:?}"),
        }
    }

    /// The message of a refusal, after which nothing has appeared.
    fn refused(system: &System, config: &mut Config, choice: &FirstStartChoice) -> String {
        let before = system.tree();
        let error = system.complete(config, choice).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        assert_eq!(system.tree(), before);
        error.message
    }

    #[test]
    fn first_start_identifies_a_path_with_control_characters() {
        let system = System::new();
        let mut config = system.config();
        let bad = config.settings_path.with_file_name("bad\nlog.txt");
        let error = system.complete(&mut config, &create_new(&bad)).unwrap_err();
        assert_eq!(error.localized.code, Code::LogPathControl);
        assert_eq!(error.localized.field.as_deref(), Some("log-file"));
        assert!(
            error
                .localized
                .value
                .as_deref()
                .unwrap()
                .contains("bad\\nlog.txt")
        );
        assert_eq!(error.localized.detail, None);
        assert!(!config.settings_path.exists());
    }

    #[test]
    fn invalid_settings_is_not_first_start() {
        let invalid = SettingsLoad::Invalid(crate::dto::PreferenceFailure {
            message: "broken".to_owned(),
            localized: MessageView::new(Code::SettingsInvalidDocument),
        });
        assert_eq!(startup_state_for(&invalid), StartupKind::Ready);
        assert_eq!(
            startup_state_for(&SettingsLoad::Missing),
            StartupKind::FirstStart
        );
        assert_eq!(
            startup_state_for(&SettingsLoad::Loaded(Settings::default())),
            StartupKind::Ready
        );
    }

    #[test]
    fn gsettings_win_over_the_rc_file() {
        let found = detect_import(Some(from_gsettings()), Path::new("/c/gtimelogrc"), &|_| {
            Some(RC.to_string())
        });
        assert_eq!(found, (ImportSource::GSettings, from_gsettings()));
    }

    #[test]
    fn without_gsettings_the_rc_file_is_read() {
        let rc = Path::new("/c/gtimelogrc");
        let asked = RefCell::new(Vec::new());
        let (source, values) = detect_import(None, rc, &|path| {
            asked.borrow_mut().push(path.to_path_buf());
            Some(RC.to_string())
        });
        assert_eq!(asked.into_inner(), [rc]);
        assert_eq!(source, ImportSource::Gtimelogrc(rc.to_path_buf()));
        assert_eq!(
            values,
            GtimelogValues {
                hours: Some(7.5),
                virtual_midnight: Some(hm(3, 30)),
                ..GtimelogValues::default()
            }
        );
    }

    #[test]
    fn without_gsettings_and_rc_file_there_are_only_the_defaults() {
        let found = detect_import(None, Path::new("/c/gtimelogrc"), &|_| None);
        assert_eq!(found, (ImportSource::Defaults, GtimelogValues::default()));
    }

    #[test]
    fn only_existing_candidates_are_offered_in_the_given_order() {
        // Not in the order of the alphabet.
        let candidates = ["/z/log", "/missing/log", "/a/log"].map(PathBuf::from);
        let info = first_start_info(
            &candidates,
            &|path| !path.starts_with("/missing"),
            PathBuf::from("/new/log"),
            ImportSource::Defaults,
            Vec::new(),
            &Settings::default(),
            timelog_core::Language::En,
        );
        assert_eq!(info.candidates, ["/z/log", "/a/log"]);
        assert_eq!(info.default_new_path, "/new/log");
    }

    #[test]
    fn the_dialog_shows_what_was_taken_over_and_from_where() {
        let preview = Settings {
            hours: 7.5,
            office_hours: 8.25,
            virtual_midnight: hm(3, 5),
            ..Settings::default()
        };
        let info = |source| {
            first_start_info(
                &[],
                &|_| true,
                PathBuf::from("/new/log"),
                source,
                vec!["hours", "virtual-midnight"],
                &preview,
                timelog_core::Language::En,
            )
        };
        let rc = info(ImportSource::Gtimelogrc(PathBuf::from("/c/gtimelogrc")));
        assert_eq!(
            rc,
            FirstStartInfo {
                language: crate::dto::LanguageView::En,
                candidates: Vec::new(),
                default_new_path: "/new/log".to_string(),
                import_source: ImportSourceView::Gtimelogrc,
                import_path: Some("/c/gtimelogrc".to_string()),
                imported_keys: vec!["hours".to_string(), "virtual-midnight".to_string()],
                hours: 7.5,
                office_hours: 8.25,
                virtual_midnight: "03:05".to_string(),
            }
        );
        let gsettings = info(ImportSource::GSettings);
        assert_eq!(gsettings.import_source, ImportSourceView::GSettings);
        assert_eq!(gsettings.import_path, None);
        let defaults = info(ImportSource::Defaults);
        assert_eq!(defaults.import_source, ImportSourceView::Defaults);
        assert_eq!(defaults.import_path, None);
    }

    #[test]
    fn a_first_start_finds_the_files_of_gtimelog_and_writes_nothing() {
        let system = System::new();
        let old = system.write("home/.gtimelog/timelog.txt", LOG);
        let xdg = system.write("home/.local/share/gtimelog/timelog.txt", LOG);
        // With `~/.gtimelog` present, the settings file of gtimelog is there.
        let rc = system.write("home/.gtimelog/gtimelogrc", RC);
        system.write(
            "home/.config/gtimelog/gtimelogrc",
            "[gtimelog]\nhours = 1\n",
        );
        let before = system.tree();

        let info = system.first_start(&mut system.config(), None);

        assert_eq!(info.candidates, [text(&old), text(&xdg)]);
        // A candidate, so the dialog does not offer to create it.
        assert_eq!(info.default_new_path, text(&old));
        assert_eq!(info.import_source, ImportSourceView::Gtimelogrc);
        assert_eq!(info.import_path, Some(text(&rc)));
        assert_eq!(info.imported_keys, ["hours", "virtual-midnight"]);
        assert_eq!((info.hours, info.office_hours), (7.5, 9.0));
        assert_eq!(info.virtual_midnight, "03:30");
        assert_eq!(system.tree(), before);
    }

    #[test]
    fn with_an_empty_gtimelog_home_the_xdg_files_come_first() {
        let system = System::new();
        let old = system.write("home/.gtimelog/timelog.txt", LOG);
        let xdg = system.write("home/.local/share/gtimelog/timelog.txt", LOG);
        system.write("home/.gtimelog/gtimelogrc", "[gtimelog]\nhours = 1\n");
        let rc = system.write("home/.config/gtimelog/gtimelogrc", RC);
        let vars = [("GTIMELOG_HOME", "")];

        let info = system.first_start_with(&vars, &mut system.config(), None);

        assert_eq!(info.candidates, [text(&xdg), text(&old)]);
        assert_eq!(info.default_new_path, text(&xdg));
        assert_eq!(info.import_path, Some(text(&rc)));
        assert_eq!(info.hours, 7.5);
    }

    #[test]
    fn the_file_in_gtimelog_home_is_offered_first_and_not_for_creation() {
        let system = System::new();
        let old = system.write("home/.gtimelog/timelog.txt", LOG);
        let own = system.write("own/timelog.txt", LOG);
        let home = text(&system.path("own"));

        let info = system.first_start_with(&[("GTIMELOG_HOME", &home)], &mut system.config(), None);

        assert_eq!(info.candidates, [text(&own), text(&old)]);
        assert_eq!(info.default_new_path, text(&own));
    }

    #[test]
    fn a_new_log_file_is_created_in_a_gtimelog_home_that_is_missing() {
        let system = System::new();
        let old = system.write("home/.gtimelog/timelog.txt", LOG);
        let home = text(&system.path("not/there/yet"));
        let vars = [("GTIMELOG_HOME", home.as_str())];
        let log = system.path("not/there/yet/timelog.txt");
        let mut config = system.config();

        let info = system.first_start_with(&vars, &mut config, None);
        // The file that is there is preselected, the new one is offered too.
        assert_eq!(info.candidates, [text(&old)]);
        assert_eq!(info.default_new_path, text(&log));
        assert!(!system.path("not").exists());

        let choice = FirstStartChoice::CreateNew {
            path: info.default_new_path,
        };
        system
            .env_with(&vars, |env| complete(&mut config, env, &choice, false))
            .unwrap();

        assert_eq!(fs::read(&log).unwrap(), b"");
        assert_eq!(saved(&config).log_file, Some(log));
        assert_eq!(fs::read_to_string(old).unwrap(), LOG);
    }

    #[test]
    fn with_a_relative_gtimelog_home_another_file_has_to_be_chosen() {
        let system = System::new();
        let other = system.write("elsewhere.txt", LOG);
        let vars = [("GTIMELOG_HOME", "relative-gtimelog-home")];
        let mut config = system.config();

        let info = system.first_start_with(&vars, &mut config, None);
        // No other place stands in for it.
        let relative = text(&Path::new("relative-gtimelog-home").join("timelog.txt"));
        assert!(info.candidates.is_empty(), "{:?}", info.candidates);
        assert_eq!(info.default_new_path, relative);

        let choice = FirstStartChoice::CreateNew {
            path: info.default_new_path,
        };
        let before = system.tree();
        let error = system
            .env_with(&vars, |env| complete(&mut config, env, &choice, false))
            .unwrap_err();
        assert_eq!(error.message, format!("Not an absolute path: {relative:?}"));
        assert_eq!(system.tree(), before);
        // Nor below the working directory.
        assert!(!Path::new("relative-gtimelog-home").exists());

        system
            .env_with(&vars, |env| {
                complete(&mut config, env, &use_existing(&other), false)
            })
            .unwrap();
        assert_eq!(saved(&config).log_file, Some(other));
    }

    #[test]
    fn a_rc_file_that_is_not_utf8_is_still_read() {
        let system = System::new();
        let rc = system.path("home/.config/gtimelog/gtimelogrc");
        fs::create_dir_all(rc.parent().unwrap()).unwrap();
        fs::write(
            &rc,
            b"[gtimelog]\nname = Zo\xEB\nvirtual_midnight = 03:30\n",
        )
        .unwrap();
        let info = system.first_start(&mut system.config(), None);
        assert_eq!(info.imported_keys, ["virtual-midnight", "name"]);
    }

    #[test]
    fn the_state_of_the_settings_is_part_of_the_ready_state() {
        let system = System::new();
        let elsewhere = system.path("elsewhere/timelog.txt");
        let named = format!("log-file = '{}'\n", elsewhere.display());
        // What the settings file says, and what the state then says.
        for (content, error, adding_disabled, log_path) in [
            (
                "hours = 5\n".to_string(),
                false,
                false,
                system.default_log(),
            ),
            (named.clone(), false, false, elsewhere.clone()),
            (
                format!("hours = 30\n{named}"),
                true,
                false,
                elsewhere.clone(),
            ),
            (
                "hours = 30\nlog-file = 5\n".to_string(),
                true,
                true,
                system.default_log(),
            ),
        ] {
            system.write("config/settings.toml", &content);
            let mut config = system.config();
            let StartupState::Ready { settings } = system.state_without_gsettings(&mut config)
            else {
                panic!("not ready: {content:?}")
            };
            assert_eq!(settings.error.is_some(), error, "{content:?}");
            assert_eq!(
                settings.error.as_deref(),
                config
                    .settings_error
                    .as_ref()
                    .map(|issue| issue.message.as_str()),
                "{content:?}"
            );
            assert_eq!(settings.adding_disabled, adding_disabled, "{content:?}");
            assert_eq!(
                settings.log_path,
                log_path.display().to_string(),
                "{content:?}"
            );
        }
    }

    #[test]
    fn a_directory_is_not_offered_as_a_log_file() {
        let system = System::new();
        fs::create_dir_all(system.default_log()).unwrap();
        let info = system.first_start(&mut system.config(), None);
        assert!(info.candidates.is_empty(), "{:?}", info.candidates);
        assert_eq!(info.import_source, ImportSourceView::Defaults);
    }

    #[test]
    fn first_start_exposes_the_desktop_language_before_saving() {
        let system = System::new();
        let mut config = system.config();
        let expected = config.language().into();
        let info = system.first_start(&mut config, None);
        assert_eq!(info.language, expected);
        assert!(!config.settings_path.exists());
    }

    #[test]
    fn with_a_settings_file_gtimelog_is_not_looked_at() {
        for content in ["hours = 5\n", "hours = \"x\"\n"] {
            let system = System::new();
            let path = system.write("config/settings.toml", content);
            let mut config = system.config();
            assert!(
                matches!(
                    system.state_without_gsettings(&mut config),
                    StartupState::Ready { .. }
                ),
                "{content:?}"
            );
            assert_eq!(fs::read_to_string(path).unwrap(), content);
        }
    }

    #[test]
    fn a_settings_file_that_appeared_meanwhile_ends_the_first_start() {
        let system = System::new();
        let mut config = system.config();
        system.write("config/settings.toml", "hours = 5\n");
        assert_eq!(
            system.state_without_gsettings(&mut config),
            StartupState::Ready {
                settings: system.settings_status(None, false)
            }
        );
        assert_eq!(config.settings.hours, 5.0);
    }

    #[test]
    fn an_existing_log_file_is_saved_with_the_imported_values_and_left_as_it_is() {
        let system = System::new();
        let log = system.write("Zoë's [logs] #1/timelog.txt", LOG);
        let mut config = system.config();
        system.first_start(&mut config, Some(from_gsettings()));

        system.complete(&mut config, &use_existing(&log)).unwrap();

        let expected = Settings {
            hours: 6.0,
            office_hours: 6.5,
            virtual_midnight: hm(4, 15),
            detail_level: DetailLevel::Grouped,
            name: "Zoë".to_string(),
            log_file: Some(log.clone()),
            ..Settings::default()
        };
        assert_eq!(saved(&config), expected);
        // The app goes on with them.
        assert_eq!(config.settings, expected);
        assert_eq!(config.log_path(), log);
        assert_eq!(
            system.state_without_gsettings(&mut config),
            StartupState::Ready {
                settings: SettingsStatusView {
                    language: config.language().into(),
                    error: None,
                    error_message: None,
                    adding_disabled: false,
                    log_path: log.display().to_string(),
                }
            }
        );
        assert_eq!(fs::read_to_string(&log).unwrap(), LOG);
    }

    #[test]
    fn an_unrelated_existing_file_needs_confirmation() {
        let system = System::new();
        let file = system.write("shopping.txt", "milk\n");
        let mut config = system.config();
        system.first_start(&mut config, None);
        let before = system.tree();

        let error = system
            .complete_with(&mut config, &use_existing(&file), false)
            .unwrap_err();

        assert_eq!(error.localized.code, Code::UnrelatedLogFile);
        assert_eq!(error.localized.path, Some(file.display().to_string()));
        assert!(config.first_start.is_some());
        assert_eq!(system.tree(), before);
        assert_eq!(fs::read_to_string(&file).unwrap(), "milk\n");
    }

    #[test]
    fn a_confirmed_unrelated_file_is_used() {
        let system = System::new();
        let file = system.write("shopping.txt", "milk\n");
        let mut config = system.config();
        system.first_start(&mut config, None);

        system
            .complete_with(&mut config, &use_existing(&file), true)
            .unwrap();

        assert_eq!(saved(&config).log_file, Some(file.clone()));
        assert_eq!(fs::read_to_string(&file).unwrap(), "milk\n");
    }

    #[test]
    fn creating_a_new_file_never_asks() {
        let system = System::new();
        let file = system.write("shopping.txt", "milk\n");
        let mut config = system.config();
        system.first_start(&mut config, None);

        system
            .complete_with(&mut config, &create_new(&file), false)
            .unwrap();

        assert_eq!(saved(&config).log_file, Some(file.clone()));
        assert_eq!(fs::read_to_string(&file).unwrap(), "milk\n");
    }

    #[test]
    fn a_new_log_file_is_created_along_with_its_directory() {
        let system = System::new();
        let mut config = system.config();
        system.first_start(&mut config, None);
        let log = system.default_log();

        system.complete(&mut config, &create_new(&log)).unwrap();

        assert_eq!(fs::read(&log).unwrap(), b"");
        assert_eq!(
            saved(&config),
            Settings {
                log_file: Some(log),
                ..Settings::default()
            }
        );
    }

    #[test]
    fn creating_a_log_file_that_is_there_uses_it_as_it_is() {
        let system = System::new();
        let log = system.write("home/.local/share/gtimelog/timelog.txt", LOG);
        let mut config = system.config();
        system.first_start(&mut config, None);

        system.complete(&mut config, &create_new(&log)).unwrap();

        assert_eq!(fs::read_to_string(&log).unwrap(), LOG);
        assert_eq!(saved(&config).log_file, Some(log));
    }

    #[test]
    fn a_log_file_to_use_has_to_be_there() {
        let system = System::new();
        let mut config = system.config();
        system.first_start(&mut config, None);
        let log = system.path("gone/timelog.txt");
        let message = refused(&system, &mut config, &use_existing(&log));
        let start = format!("Could not use log file {}: ", log.display());
        assert!(message.starts_with(&start), "{message}");
        assert!(config.first_start.is_some());
    }

    #[test]
    fn a_directory_cannot_be_the_log_file() {
        let system = System::new();
        let directory = system.path("logs");
        fs::create_dir(&directory).unwrap();
        let mut config = system.config();
        system.first_start(&mut config, None);
        for choice in [use_existing(&directory), create_new(&directory)] {
            let message = refused(&system, &mut config, &choice);
            assert!(message.contains(&text(&directory)), "{message}");
        }
    }

    #[test]
    fn a_relative_path_is_refused() {
        let system = System::new();
        let mut config = system.config();
        system.first_start(&mut config, None);
        // `Cargo.toml` is there relative to the working directory of the tests.
        for path in ["", "Cargo.toml", "~/timelog.txt"] {
            let choice = FirstStartChoice::UseExisting {
                path: path.to_string(),
            };
            let message = refused(&system, &mut config, &choice);
            assert_eq!(message, format!("Not an absolute path: {path:?}"));
        }
    }

    #[test]
    fn a_log_file_that_cannot_be_created_can_be_tried_again() {
        let system = System::new();
        // A file stands where the directory is needed.
        let blocker = system.write("logs", "in the way");
        let log = blocker.join("timelog.txt");
        let mut config = system.config();
        system.first_start(&mut config, Some(from_gsettings()));

        let message = refused(&system, &mut config, &create_new(&log));
        let start = format!("Could not create log file {}: ", log.display());
        assert!(message.starts_with(&start), "{message}");

        fs::remove_file(&blocker).unwrap();
        system.complete(&mut config, &create_new(&log)).unwrap();
        assert_eq!(saved(&config).hours, 6.0);
    }

    #[cfg(unix)]
    #[test]
    fn settings_that_cannot_be_saved_can_be_tried_again() {
        use std::os::unix::fs::PermissionsExt;

        let system = System::new();
        let log = system.write("timelog.txt", LOG);
        let directory = system.path("config");
        fs::create_dir(&directory).unwrap();
        let allow = |mode| {
            fs::set_permissions(&directory, fs::Permissions::from_mode(mode)).unwrap();
        };
        let mut config = system.config();
        system.first_start(&mut config, Some(from_gsettings()));
        // There is no settings file, and none can be written.
        allow(0o500);
        if fs::write(directory.join("probe"), "").is_ok() {
            // Permissions do not stop this user, who is probably root.
            return;
        }

        let message = refused(&system, &mut config, &use_existing(&log));
        let start = format!(
            "Could not save the settings to {}: ",
            config.settings_path.display()
        );
        assert!(message.starts_with(&start), "{message}");
        assert_eq!(config.settings, Settings::default());
        assert_eq!(config.first_start, Some(from_gsettings()));

        allow(0o700);
        system.complete(&mut config, &use_existing(&log)).unwrap();
        assert_eq!(saved(&config).log_file, Some(log.clone()));
        assert_eq!(saved(&config).hours, 6.0);
        assert_eq!(fs::read_to_string(log).unwrap(), LOG);
    }

    #[test]
    fn a_settings_file_that_appeared_meanwhile_is_not_overwritten() {
        for content in ["hours = 5\n", "hours = \"x\"\n"] {
            let system = System::new();
            let mut config = system.config();
            system.first_start(&mut config, None);
            let path = system.write("config/settings.toml", content);
            // Not even the log file is created then.
            let choice = create_new(&system.default_log());
            let message = refused(&system, &mut config, &choice);
            assert!(message.contains(&text(&path)), "{message}");
            assert!(message.contains("restart"), "{message}");
            assert_eq!(fs::read_to_string(path).unwrap(), content);
        }
    }

    #[test]
    fn without_a_first_start_nothing_is_saved() {
        let system = System::new();
        let path = system.write("config/settings.toml", "hours = 5\n");
        let mut config = system.config();
        // Even if the settings file is gone by now.
        fs::remove_file(path).unwrap();
        let choice = create_new(&system.default_log());
        let message = refused(&system, &mut config, &choice);
        assert_eq!(message, "The first start has already been completed");
    }

    #[test]
    fn the_first_start_can_be_completed_only_once() {
        let system = System::new();
        let mut config = system.config();
        system.first_start(&mut config, None);
        system
            .complete(&mut config, &create_new(&system.default_log()))
            .unwrap();
        let path = config.settings_path.clone();
        let content = fs::read(&path).unwrap();
        let other = create_new(&system.path("other.txt"));
        refused(&system, &mut config, &other);
        assert_eq!(fs::read(path).unwrap(), content);
    }

    // Of the three systems only Linux takes file names that are not Unicode.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_path_that_is_not_unicode_is_refused_rather_than_saved_changed() {
        use std::os::unix::ffi::OsStringExt;

        let system = System::new();
        let home = system.path("").join(OsString::from_vec(b"h\xff".to_vec()));
        let existing = home.join(".gtimelog/timelog.txt");
        fs::create_dir_all(existing.parent().unwrap()).unwrap();
        fs::write(&existing, LOG).unwrap();
        let env = Env {
            var: &|_| None,
            home: &home,
            is_dir: &Path::is_dir,
        };
        let mut config = system.config();
        let StartupState::FirstStart { info } = startup_state(&mut config, &env, || None) else {
            panic!("not a first start");
        };
        // The dialog gets the paths with the odd byte replaced.
        assert!(info.default_new_path.contains('\u{fffd}'));
        let choices = [
            FirstStartChoice::CreateNew {
                path: info.default_new_path,
            },
            FirstStartChoice::UseExisting {
                path: info.candidates[0].clone(),
            },
        ];
        let before = system.tree();
        for choice in choices {
            let error = complete(&mut config, &env, &choice, false).unwrap_err();
            assert_eq!(error.kind, CommandErrorKind::Io);
            assert!(
                error.message.contains("not valid Unicode"),
                "{}",
                error.message
            );
        }
        assert_eq!(system.tree(), before);
    }

    #[test]
    fn the_user_interface_gets_and_sends_what_it_expects() {
        let info = first_start_info(
            &[PathBuf::from("/a/log")],
            &|_| true,
            PathBuf::from("/new/log"),
            ImportSource::GSettings,
            vec!["hours"],
            &Settings::default(),
            timelog_core::Language::En,
        );
        assert_eq!(
            serde_json::to_value(StartupState::FirstStart { info }).unwrap(),
            serde_json::json!({
                "kind": "firstStart",
                "info": {
                    "language": "en",
                    "candidates": ["/a/log"],
                    "defaultNewPath": "/new/log",
                    "importSource": "gsettings",
                    "importPath": null,
                    "importedKeys": ["hours"],
                    "hours": 8.0,
                    "officeHours": 9.0,
                    "virtualMidnight": "02:00",
                },
            })
        );
        assert_eq!(
            serde_json::to_value(StartupState::Ready {
                settings: SettingsStatusView {
                    language: crate::dto::LanguageView::De,
                    error: Some("broken".to_string()),
                    error_message: None,
                    adding_disabled: true,
                    log_path: "/a/log".to_string(),
                }
            })
            .unwrap(),
            serde_json::json!({
                "kind": "ready",
                "settings": {
                    "language": "de",
                    "error": "broken",
                    "errorMessage": null,
                    "addingDisabled": true,
                    "logPath": "/a/log",
                },
            })
        );
        for (source, name) in [
            (ImportSourceView::Gtimelogrc, "gtimelogrc"),
            (ImportSourceView::Defaults, "defaults"),
        ] {
            assert_eq!(serde_json::to_value(source).unwrap(), name);
        }
        for (sent, choice) in [
            ("useExisting", use_existing(Path::new("/a/log"))),
            ("createNew", create_new(Path::new("/a/log"))),
        ] {
            let sent = serde_json::json!({ "kind": sent, "path": "/a/log" });
            assert_eq!(
                serde_json::from_value::<FirstStartChoice>(sent).unwrap(),
                choice
            );
        }
    }
}
