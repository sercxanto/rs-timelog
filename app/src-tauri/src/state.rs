//! What the app knows while it runs: its settings and where they came from,
//! and the log file as last read.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use timelog_core::settings::{LogPathError, resolve_override};
use timelog_core::{
    ARCHIVE_FOLDER_NAME, Env, GtimelogValues, LOG_FILE_NAME, Language, LogFileEntry, ParsedLog,
    Settings, expand_tilde, gtimelog_dirs,
};
use timelog_file::read_log;

use crate::first_start::{StartupKind, startup_state_for};
use crate::log_cache::LogCache;
use crate::settings_store::{self, SettingsLoad};
use crate::watch::{self, LogWatcher};

/// The settings in use.
#[derive(Clone, Debug)]
pub struct Config {
    pub settings: Settings,
    /// The settings file, whether it exists or not.
    pub settings_path: PathBuf,
    /// Why the settings file cannot be used, if it cannot.
    pub settings_error: Option<crate::dto::PreferenceFailure>,
    /// Set if the settings file cannot be used and may name a log file which
    /// cannot be told from it. The default one is shown then, but nothing must
    /// be appended.
    pub log_file_unknown: bool,
    /// Set while the first start has not been completed: the settings taken
    /// from gtimelog, which are saved then.
    pub first_start: Option<GtimelogValues>,
}

impl Config {
    /// Reads the settings file at `settings_path`, which is never written here.
    /// Without a usable file the default settings are used, except for a log
    /// file which an unusable one still names.
    pub fn load(settings_path: PathBuf) -> Self {
        let (load, log_file) = settings_store::load_with_log_file(&settings_path);
        Self::from_load(settings_path, load, log_file)
    }

    pub(crate) fn from_load(
        settings_path: PathBuf,
        load: SettingsLoad,
        log_file: LogFileEntry,
    ) -> Self {
        let first_start =
            (startup_state_for(&load) == StartupKind::FirstStart).then(GtimelogValues::default);
        let mut log_file_unknown = false;
        let (settings, settings_error) = match load {
            SettingsLoad::Loaded(settings) => (settings, None),
            SettingsLoad::Missing => (Settings::default(), None),
            SettingsLoad::Invalid(why) => {
                let mut settings = Settings::default();
                match log_file {
                    LogFileEntry::Path(path) => settings.log_file = Some(path),
                    LogFileEntry::Absent => {}
                    LogFileEntry::Unreadable => log_file_unknown = true,
                }
                (settings, Some(why))
            }
        };
        Self {
            settings,
            settings_path,
            settings_error,
            log_file_unknown,
            first_start,
        }
    }

    /// The language used for the current settings, including during first start.
    pub fn language(&self) -> Language {
        let locale = self
            .settings
            .language
            .is_none()
            .then(crate::locale::desktop_locale)
            .flatten();
        Language::resolve(self.settings.language.as_deref(), locale.as_deref())
    }

    /// The log file: the one of the settings, or else the one gtimelog uses.
    pub fn log_path(&self) -> PathBuf {
        with_system_env(|env| self.log_path_in(env))
    }

    /// [`Self::log_path`] as seen in `env`.
    pub fn log_path_in(&self, env: &Env) -> PathBuf {
        resolve_log_path(&self.settings, env)
    }
}

/// Calls `f` with what finding the files of gtimelog needs to know about this
/// system.
pub fn with_system_env<T>(f: impl FnOnce(&Env) -> T) -> T {
    // Without a home directory, which a desktop session always has, the paths
    // below it become relative ones.
    let home = dirs::home_dir().unwrap_or_default();
    f(&Env {
        var: &|name| std::env::var_os(name),
        home: &home,
        is_dir: &Path::is_dir,
    })
}

/// The log file `settings` name, or else the one gtimelog uses in `env`.
///
/// As the settings file is written by hand, an empty `log-file` counts as unset
/// and a leading `~` stands for the home directory.
pub(crate) fn resolve_log_path(settings: &Settings, env: &Env) -> PathBuf {
    match &settings.log_file {
        Some(path) if !path.as_os_str().is_empty() => expand_tilde(path, env.home),
        _ => gtimelog_dirs(env).data_dir.join(LOG_FILE_NAME),
    }
}

/// The folder for archived months: the one `settings` name, or else `archive`
/// next to `log_path`.
///
/// As the settings file is written by hand, an empty `archive-folder` counts as
/// unset and a leading `~/` stands for the home directory. A relative folder
/// would depend on the working directory and is refused.
///
/// # Errors
///
/// Fails if the configured folder is not valid Unicode, has control characters
/// or is not absolute.
pub(crate) fn resolve_archive_dir(
    settings: &Settings,
    log_path: &Path,
    env: &Env,
) -> Result<PathBuf, LogPathError> {
    let configured = match &settings.archive_folder {
        Some(folder) => resolve_override(folder, env.home)?,
        None => None,
    };
    Ok(configured.unwrap_or_else(|| {
        log_path
            .parent()
            .unwrap_or(Path::new(""))
            .join(ARCHIVE_FOLDER_NAME)
    }))
}

/// The state shared by the commands.
///
/// Whoever needs both locks takes the one on `config` first, then the one on
/// `cache`.
pub struct AppState {
    config: Mutex<Config>,
    pub(crate) preferences: Mutex<crate::preferences::Session>,
    pub(crate) autostart: Option<Box<dyn crate::autostart::Backend>>,
    /// Watches the log file in use, if it can be watched.
    watcher: Mutex<Option<LogWatcher>>,
    /// The log file as last read, for display only: nothing is ever appended
    /// on the grounds of it.
    cache: Mutex<Option<LogCache>>,
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self {
            config: Mutex::new(config),
            preferences: Mutex::default(),
            autostart: None,
            watcher: Mutex::new(None),
            cache: Mutex::new(None),
        }
    }

    /// Exclusive access to the settings in use.
    pub fn lock(&self) -> MutexGuard<'_, Config> {
        // Nothing leaves the configuration half changed, so it stays usable
        // after a panic.
        self.config.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The log file in use.
    pub fn log_path(&self) -> PathBuf {
        self.lock().log_path()
    }

    /// Keeps `log`, just read from `path`, in place of what was kept before.
    pub fn store_log(&self, path: PathBuf, log: ParsedLog) {
        *self.lock_cache() = Some(LogCache::new(path, log));
    }

    /// Calls `f` with the log file at `path` as last read. If nothing is kept
    /// for that file, it is read and kept first.
    ///
    /// # Errors
    ///
    /// Fails if the file has to be read and cannot be.
    pub fn with_log<T>(&self, path: &Path, f: impl FnOnce(&LogCache) -> T) -> io::Result<T> {
        let mut cache = self.lock_cache();
        if let Some(kept) = cache.as_ref().filter(|kept| kept.path == path) {
            return Ok(f(kept));
        }
        let kept = cache.insert(LogCache::new(path.to_path_buf(), read_log(path)?));
        Ok(f(kept))
    }

    pub(crate) fn clear_cache(&self) {
        *self.lock_cache() = None;
    }

    fn lock_cache(&self) -> MutexGuard<'_, Option<LogCache>> {
        // A panic leaves either the old state or the new one.
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Watches the log file in use and calls `on_change` when it changes, in
    /// place of any watching started before. If the file cannot be watched,
    /// nothing is, and the user interface has to do with reading it again when
    /// the window gets the focus.
    pub fn watch_log(&self, on_change: impl Fn() + Send + 'static) {
        // Held throughout, so that of two calls the later one wins.
        let mut watcher = self.watcher.lock().unwrap_or_else(PoisonError::into_inner);
        // The lock on the settings is released again right here.
        let path = self.log_path();
        *watcher = watch::watch_log(&path, on_change)
            .inspect_err(|error| log::warn!("Not watching {}: {error}", path.display()))
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
    use std::time::Duration;

    use tempfile::TempDir;

    use super::*;

    /// The log path for `log_file`, with the home directory `/h` and the
    /// environment variables `vars`.
    fn resolved(log_file: Option<&str>, vars: &[(&str, &str)]) -> PathBuf {
        let settings = Settings {
            log_file: log_file.map(PathBuf::from),
            ..Settings::default()
        };
        let env = Env {
            var: &|name| {
                vars.iter()
                    .find(|(known, _)| *known == name)
                    .map(|(_, value)| OsString::from(value))
            },
            home: Path::new("/h"),
            is_dir: &|_| false,
        };
        resolve_log_path(&settings, &env)
    }

    #[test]
    fn the_log_file_of_the_settings_wins() {
        let vars = [("GTIMELOG_HOME", "/g")];
        assert_eq!(
            resolved(Some("/data/log.txt"), &vars),
            Path::new("/data/log.txt")
        );
    }

    #[test]
    fn without_a_log_file_the_one_of_gtimelog_is_used() {
        assert_eq!(
            resolved(None, &[]),
            Path::new("/h/.local/share/gtimelog/timelog.txt")
        );
        assert_eq!(
            resolved(None, &[("GTIMELOG_HOME", "/g")]),
            Path::new("/g/timelog.txt")
        );
    }

    #[test]
    fn an_empty_log_file_counts_as_unset() {
        assert_eq!(
            resolved(Some(""), &[("GTIMELOG_HOME", "/g")]),
            Path::new("/g/timelog.txt")
        );
    }

    #[test]
    fn a_leading_tilde_in_the_log_file_is_the_home_directory() {
        assert_eq!(
            resolved(Some("~/logs/t.txt"), &[]),
            Path::new("/h/logs/t.txt")
        );
        assert_eq!(resolved(Some("~"), &[]).as_os_str(), "/h");
        // Only a component of its own is the home directory.
        assert_eq!(resolved(Some("~x/t.txt"), &[]), Path::new("~x/t.txt"));
        assert_eq!(resolved(Some("/a/~/t.txt"), &[]), Path::new("/a/~/t.txt"));
    }

    /// An absolute path on every platform: `/name` on Unix, `C:\name` on Windows.
    fn root(name: &str) -> PathBuf {
        let base = if cfg!(windows) { "C:\\" } else { "/" };
        Path::new(base).join(name)
    }

    /// The archive folder for `archive_folder` and the log file `<root>/l/timelog.txt`,
    /// with the home directory `<root>/h`.
    fn archive_dir(archive_folder: Option<&str>) -> Result<PathBuf, LogPathError> {
        let settings = Settings {
            archive: true,
            archive_folder: archive_folder.map(PathBuf::from),
            ..Settings::default()
        };
        let home = root("h");
        let env = Env {
            var: &|_| None,
            home: &home,
            is_dir: &|_| false,
        };
        resolve_archive_dir(&settings, &root("l").join("timelog.txt"), &env)
    }

    #[test]
    fn archive_dir_defaults_to_archive_next_to_the_log() {
        // Unset and empty both mean the default.
        for folder in [None, Some("")] {
            assert_eq!(archive_dir(folder), Ok(root("l").join("archive")));
        }
    }

    #[test]
    fn archive_dir_of_the_settings_is_used_as_it_is_when_absolute() {
        let folder = root("a").join("b");
        assert_eq!(archive_dir(folder.to_str()), Ok(folder));
    }

    #[test]
    fn archive_dir_expands_tilde_and_rejects_relative() {
        assert_eq!(archive_dir(Some("~/x")), Ok(root("h").join("x")));
        assert_eq!(archive_dir(Some("x")), Err(LogPathError::NotAbsolute));
        assert_eq!(archive_dir(Some("~x/y")), Err(LogPathError::NotAbsolute));
    }

    #[test]
    fn archive_dir_rejects_control_characters() {
        assert_eq!(
            archive_dir(Some("/a\tb")),
            Err(LogPathError::ControlCharacters)
        );
    }

    #[test]
    fn loads_the_settings_file() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        fs::write(&path, "log-file = \"~/data/log.txt\"\n").unwrap();
        let config = Config::load(path.clone());
        assert_eq!(config.settings_path, path);
        assert_eq!(config.settings_error, None);
        assert_eq!(
            config.log_path(),
            dirs::home_dir().unwrap().join("data/log.txt")
        );
        // The shared state answers alike.
        assert_eq!(
            AppState::new(config).log_path(),
            dirs::home_dir().unwrap().join("data/log.txt")
        );
    }

    /// Watches the log file of `state`; every change sends to the receiver.
    fn watch(state: &AppState) -> Receiver<()> {
        let (sender, calls) = channel();
        state.watch_log(move || {
            let _ = sender.send(());
        });
        calls
    }

    /// State naming `log_file` in its settings.
    fn state_for(log_file: &Path) -> AppState {
        let mut config = Config::load(log_file.with_extension("no-settings"));
        config.settings.log_file = Some(log_file.to_path_buf());
        AppState::new(config)
    }

    /// Long enough for a call to arrive, or for the watching to end.
    const ARRIVAL: Duration = Duration::from_secs(10);

    #[test]
    fn the_log_file_in_use_is_watched() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        let state = state_for(&path);
        let calls = watch(&state);
        fs::write(&path, "# new\n").unwrap();
        calls.recv_timeout(ARRIVAL).expect("no call");
    }

    #[test]
    fn watching_a_new_log_file_ends_watching_the_old_one() {
        let old = TempDir::new().unwrap();
        let new = TempDir::new().unwrap();
        let state = state_for(&old.path().join("timelog.txt"));
        let old_calls = watch(&state);
        let new_path = new.path().join("other.txt");
        state.lock().settings.log_file = Some(new_path.clone());
        let new_calls = watch(&state);
        // The old callback is gone.
        assert_eq!(
            old_calls.recv_timeout(ARRIVAL),
            Err(RecvTimeoutError::Disconnected)
        );
        fs::write(&new_path, "# new\n").unwrap();
        new_calls.recv_timeout(ARRIVAL).expect("no call");
    }

    #[test]
    fn a_folder_that_has_appeared_is_watched_on_the_next_try() {
        // As after a first start which creates the log file in a new folder.
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("gtimelog");
        let path = folder.join("timelog.txt");
        let state = state_for(&path);
        let without_folder = watch(&state);
        assert_eq!(
            without_folder.recv_timeout(ARRIVAL),
            Err(RecvTimeoutError::Disconnected)
        );
        fs::create_dir(&folder).unwrap();
        let calls = watch(&state);
        fs::write(&path, "# new\n").unwrap();
        calls.recv_timeout(ARRIVAL).expect("no call");
    }

    #[test]
    fn a_log_file_that_cannot_be_watched_ends_watching_the_old_one() {
        let directory = TempDir::new().unwrap();
        let state = state_for(&directory.path().join("timelog.txt"));
        let old_calls = watch(&state);
        state.lock().settings.log_file = Some(directory.path().join("none/timelog.txt"));
        let _calls = watch(&state);
        assert_eq!(
            old_calls.recv_timeout(ARRIVAL),
            Err(RecvTimeoutError::Disconnected)
        );
    }

    const LOG: &str = "2026-11-26 08:30: arrived\n2026-11-26 09:15: Mail\n";

    /// The candidates of completion for `path` that `state` gives.
    fn candidates(state: &AppState, path: &Path) -> Vec<String> {
        state
            .with_log(path, |cache| cache.completion.candidates().to_vec())
            .unwrap()
    }

    #[test]
    fn suggestions_come_from_the_cache_without_reading_the_file() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, LOG).unwrap();
        let state = state_for(&path);
        state.store_log(path.clone(), read_log(&path).unwrap());
        // Read again, the file would give no candidates at all.
        fs::remove_file(&path).unwrap();
        assert_eq!(candidates(&state, &path), ["Mail", "arrived"]);
    }

    #[test]
    fn without_a_stored_log_the_file_is_read_and_kept() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, LOG).unwrap();
        let state = state_for(&path);
        assert_eq!(candidates(&state, &path), ["Mail", "arrived"]);
        fs::remove_file(&path).unwrap();
        assert_eq!(candidates(&state, &path), ["Mail", "arrived"]);
    }

    #[test]
    fn another_log_file_is_read_afresh() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        let other = directory.path().join("other.txt");
        fs::write(&path, LOG).unwrap();
        fs::write(&other, "2026-11-26 10:00: Review\n").unwrap();
        let state = state_for(&path);
        state.store_log(path.clone(), read_log(&path).unwrap());
        assert_eq!(candidates(&state, &other), ["Review"]);
        // Which is kept from now on.
        fs::remove_file(&other).unwrap();
        assert_eq!(candidates(&state, &other), ["Review"]);
    }

    #[test]
    fn a_log_file_that_cannot_be_read_is_an_error_and_not_kept() {
        // A directory cannot be read as a file.
        let directory = TempDir::new().unwrap();
        let state = state_for(&directory.path().join("timelog.txt"));
        assert!(state.with_log(directory.path(), |_| ()).is_err());
        assert!(state.cache.lock().unwrap().is_none());
    }

    #[test]
    fn reading_a_view_again_refreshes_the_cache() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, LOG).unwrap();
        let state = state_for(&path);
        assert_eq!(candidates(&state, &path), ["Mail", "arrived"]);
        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        io::Write::write_all(&mut file, b"2026-11-26 10:00: Review\n").unwrap();
        drop(file);
        let now = chrono::NaiveDate::from_ymd_opt(2026, 11, 26)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        crate::commands::log_view_at(
            &state,
            &crate::dto::LogViewRequest {
                refresh: true,
                ..Default::default()
            },
            now,
        )
        .unwrap();
        assert_eq!(candidates(&state, &path), ["Review", "Mail", "arrived"]);
    }

    #[test]
    fn only_a_missing_settings_file_makes_a_first_start() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        assert_eq!(
            Config::load(path.clone()).first_start,
            Some(GtimelogValues::default())
        );
        for content in ["hours = 5\n", "hours = \"x\"\n"] {
            fs::write(&path, content).unwrap();
            assert_eq!(Config::load(path.clone()).first_start, None, "{content:?}");
        }
    }

    #[test]
    fn without_a_settings_file_the_defaults_are_used_and_nothing_is_written() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        let config = Config::load(path.clone());
        assert_eq!(config.settings, Settings::default());
        assert_eq!(config.settings_error, None);
        assert!(!path.exists());
    }

    /// The configuration from a settings file with `content`, which cannot be
    /// used and must stay as it is.
    fn invalid(content: &str) -> Config {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        fs::write(&path, content).unwrap();
        let config = Config::load(path.clone());
        assert!(config.settings_error.is_some(), "{content:?}");
        assert_eq!(config.first_start, None, "{content:?}");
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
        config
    }

    /// The log file in use without any settings.
    fn default_log() -> PathBuf {
        with_system_env(|env| resolve_log_path(&Settings::default(), env))
    }

    #[test]
    fn an_invalid_settings_file_gives_the_defaults_except_for_the_log_file() {
        let config = invalid("log-file = \"~/data/log.txt\"\nname = \"Max\"\nhours = \"x\"\n");
        assert_eq!(
            config.settings,
            Settings {
                log_file: Some(PathBuf::from("~/data/log.txt")),
                ..Settings::default()
            }
        );
        assert!(
            config
                .settings_error
                .is_some_and(|error| error.message.contains("hours"))
        );
    }

    #[test]
    fn the_log_file_that_can_still_be_read_is_used() {
        for content in [
            "log-file = \"~/data/log.txt\"\nhours = 30\n",
            "log-file = \"~/data/log.txt\"\nvirtual-midnight = 03:00\n",
            "virtual-midnight = 3 a.m.\nlog-file = \"~/data/log.txt\"\n",
            "name = Max\nlog-file = '~/data/log.txt'\n",
        ] {
            let config = invalid(content);
            assert_eq!(
                config.log_path(),
                dirs::home_dir().unwrap().join("data/log.txt"),
                "{content:?}"
            );
            assert!(!config.log_file_unknown, "{content:?}");
        }
    }

    #[test]
    fn a_salvaged_log_file_gets_the_usual_handling() {
        let config = invalid("log-file = \"~/logs/t.txt\"\nhours = 30\n");
        let home = with_system_env(|env| env.home.to_path_buf());
        assert_eq!(config.log_path(), home.join("logs/t.txt"));
        assert!(!config.log_file_unknown);

        let config = invalid("log-file = \"\"\nhours = 30\n");
        assert_eq!(config.log_path(), default_log());
        assert!(!config.log_file_unknown);
    }

    #[test]
    fn with_a_log_file_entry_that_cannot_be_read_it_is_unknown() {
        for content in [
            "log-file = \"C:\\Users\\you\\timelog.txt\"\n",
            "log-file = 5\n",
            "log-file = ~/data/log.txt\n",
        ] {
            let config = invalid(content);
            assert!(config.log_file_unknown, "{content:?}");
            // The default one is shown.
            assert_eq!(config.settings, Settings::default(), "{content:?}");
            assert_eq!(config.log_path(), default_log());
        }
    }

    #[test]
    fn with_a_settings_file_that_cannot_be_read_the_log_file_is_unknown() {
        // A directory where the file should be cannot be read as a file.
        let directory = TempDir::new().unwrap();
        let config = Config::load(directory.path().to_path_buf());
        assert!(config.settings_error.is_some());
        assert!(config.log_file_unknown);
        assert_eq!(config.log_path(), default_log());
    }

    #[test]
    fn without_a_log_file_entry_the_default_log_is_the_configured_one() {
        for content in [
            "hours = 30\n",
            "name = Max\n# log-file = \"~/data/log.txt\"\n",
            "# log-file = \"C:\\x\"\nhours = 30\n",
        ] {
            let config = invalid(content);
            assert!(!config.log_file_unknown, "{content:?}");
            assert_eq!(config.settings, Settings::default(), "{content:?}");
        }
    }

    #[test]
    fn a_usable_or_missing_settings_file_leaves_no_doubt_about_the_log_file() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        assert!(!Config::load(path.clone()).log_file_unknown);
        fs::write(&path, "hours = 5\n").unwrap();
        assert!(!Config::load(path).log_file_unknown);
    }
}
