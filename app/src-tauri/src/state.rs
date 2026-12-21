//! What the app knows while it runs: its settings and where they came from,
//! and the log file as last read.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use timelog_core::settings::{LogPathError, resolve_override};
use timelog_core::{
    ARCHIVE_FOLDER_NAME, Env, GtimelogValues, LOG_FILE_NAME, Language, ParsedLog, Settings,
    expand_tilde, gtimelog_dirs,
};
use timelog_file::read_log;

use crate::dto::{CommandError, MessageCode, MessageView};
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
    pub settings_error: Option<MessageView>,
    /// The last active log path, retained during recovery for alias checks only.
    pub(crate) previous_log_path: Option<PathBuf>,
    /// Set while the first start has not been completed: the settings taken
    /// from gtimelog, which are saved then.
    pub first_start: Option<GtimelogValues>,
}

impl Config {
    /// Reads the settings file without modifying it.
    pub fn load(settings_path: PathBuf) -> Self {
        let load = settings_store::load(&settings_path);
        Self::from_load(settings_path, load)
    }

    fn from_load(settings_path: PathBuf, load: SettingsLoad) -> Self {
        let first_start = matches!(load, SettingsLoad::Missing).then(GtimelogValues::default);
        let (settings, settings_error) = match load {
            SettingsLoad::Loaded(settings) => (settings, None),
            SettingsLoad::Missing => (Settings::default(), None),
            SettingsLoad::Invalid(why) => (Settings::default(), Some(why)),
        };
        Self {
            settings,
            settings_path,
            settings_error,
            previous_log_path: None,
            first_start,
        }
    }

    pub(crate) fn read_settings(&self) -> (SettingsLoad, Option<settings_store::SettingsDocument>) {
        if let Some(error) = self.settings_alias() {
            return (SettingsLoad::Invalid(error), None);
        }
        settings_store::read_document(&self.settings_path)
    }

    pub(crate) fn settings_alias(&self) -> Option<MessageView> {
        let active = self.active_log_path().ok();
        let log = active.as_ref().or(self.previous_log_path.as_ref())?;
        settings_store::existing_alias(&self.settings_path, log)
    }

    pub(crate) fn replace_settings(&mut self, load: SettingsLoad) {
        let mut next = Self::from_load(self.settings_path.clone(), load);
        if !next.is_ready() {
            next.previous_log_path = self
                .active_log_path()
                .ok()
                .or_else(|| self.previous_log_path.take());
        }
        *self = next;
    }

    pub(crate) fn is_ready(&self) -> bool {
        self.settings_error.is_none() && self.first_start.is_none()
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

    /// The log file when settings permit normal operation.
    pub fn active_log_path(&self) -> Result<PathBuf, CommandError> {
        with_system_env(|env| self.active_log_path_in(env))
    }

    pub(crate) fn active_log_path_in(&self, env: &Env) -> Result<PathBuf, CommandError> {
        if let Some(error) = &self.settings_error {
            return Err(CommandError::failed(error.clone()));
        }
        if self.first_start.is_some() {
            return Err(CommandError::failed(MessageView::new(
                MessageCode::FirstStartPending,
            )));
        }
        Ok(resolve_log_path(&self.settings, env))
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
    /// Watches the log file in use, if it can be watched.
    watcher: Mutex<Option<LogWatcher>>,
    /// The log file as last read, for display only: nothing is ever appended
    /// on the grounds of it.
    cache: Arc<Mutex<Option<LogCache>>>,
}

fn invalidating(
    cache: Arc<Mutex<Option<LogCache>>>,
    on_change: impl Fn() + Send + 'static,
) -> impl Fn() + Send + 'static {
    move || {
        *cache.lock().unwrap_or_else(PoisonError::into_inner) = None;
        on_change();
    }
}

impl AppState {
    pub fn new(config: Config) -> Self {
        Self {
            config: Mutex::new(config),
            preferences: Mutex::default(),
            watcher: Mutex::new(None),
            cache: Arc::default(),
        }
    }

    /// Exclusive access to the settings in use.
    pub fn lock(&self) -> MutexGuard<'_, Config> {
        // Nothing leaves the configuration half changed, so it stays usable
        // after a panic.
        self.config.lock().unwrap_or_else(PoisonError::into_inner)
    }

    #[cfg(test)]
    pub(crate) fn log_path(&self) -> PathBuf {
        self.lock().active_log_path().unwrap()
    }

    /// Keep invalidation serialized with the entire append read-back.
    pub(crate) fn reread_log(
        &self,
        path: &Path,
        read: impl FnOnce(&Path) -> io::Result<ParsedLog>,
    ) -> io::Result<()> {
        let mut cache = self.lock_cache();
        *cache = None;
        *cache = Some(LogCache::new(path.to_path_buf(), read(path)?));
        Ok(())
    }

    /// Reports and previews always read independently of the display cache.
    pub(crate) fn read_fresh(&self, path: &Path) -> io::Result<ParsedLog> {
        read_log(path).inspect_err(|_| self.clear_cache())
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
        *cache = None;
        let kept = cache.insert(LogCache::new(path.to_path_buf(), read_log(path)?));
        Ok(f(kept))
    }

    pub(crate) fn clear_cache(&self) {
        *self.lock_cache() = None;
    }

    #[cfg(test)]
    pub(crate) fn has_log_cache(&self) -> bool {
        self.lock_cache().is_some()
    }

    #[cfg(test)]
    pub(crate) fn has_log_watcher(&self) -> bool {
        self.watcher.lock().unwrap().is_some()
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
        let config = self.lock();
        *watcher = config.active_log_path().ok().and_then(|path| {
            watch::watch_log(&path, invalidating(Arc::clone(&self.cache), on_change))
                .inspect_err(|error| log::warn!("Not watching {}: {error}", path.display()))
                .ok()
        });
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
            config.active_log_path().unwrap(),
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
        config.first_start = None;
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
        assert!(candidates(&state, &path).is_empty());
        fs::write(&path, LOG).unwrap();
        calls.recv_timeout(ARRIVAL).expect("no call");
        assert!(!state.has_log_cache());
        assert_eq!(candidates(&state, &path), ["Mail", "arrived"]);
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
    fn a_folder_that_is_not_there_yet_is_watched_once_it_is() {
        // As after a first start which creates the log file in a new folder.
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("gtimelog");
        let path = folder.join("timelog.txt");
        let state = state_for(&path);
        let calls = watch(&state);
        fs::create_dir(&folder).unwrap();
        fs::write(&path, "# new\n").unwrap();
        calls.recv_timeout(ARRIVAL).expect("no call");
    }

    #[test]
    fn a_log_file_that_cannot_be_watched_ends_watching_the_old_one() {
        let directory = TempDir::new().unwrap();
        let state = state_for(&directory.path().join("timelog.txt"));
        let old_calls = watch(&state);
        // A path that names no file.
        state.lock().settings.log_file = Some(directory.path().join(".."));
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
    fn change_during_read_back_invalidates_before_emitting() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, LOG).unwrap();
        let state = state_for(&path);
        state.with_log(&path, |_| ()).unwrap();
        let (start, ready) = channel();
        let (ack, started) = channel();
        let (send, emitted) = channel();
        let cache = Arc::clone(&state.cache);
        let change = invalidating(Arc::clone(&cache), move || {
            send.send(cache.try_lock().is_ok_and(|entry| entry.is_none()))
                .unwrap();
        });
        std::thread::scope(|scope| {
            scope.spawn(move || {
                ready.recv_timeout(ARRIVAL).unwrap();
                ack.send(()).unwrap();
                change();
            });
            crate::commands::add_entry_at(&state, "Lunch", crate::commands::now, |path| {
                let old = read_log(path)?;
                fs::write(path, "2026-11-26 10:00: Review\n")?;
                start.send(()).unwrap();
                started.recv_timeout(ARRIVAL).unwrap();
                assert!(matches!(
                    state.cache.try_lock(),
                    Err(std::sync::TryLockError::WouldBlock)
                ));
                Ok(old)
            })
            .unwrap();
            assert!(emitted.recv_timeout(ARRIVAL).unwrap());
        });
        assert!(!state.has_log_cache());
        assert_eq!(candidates(&state, &path), ["Review"]);
    }

    #[test]
    fn suggestions_come_from_the_cache_without_reading_the_file() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("timelog.txt");
        fs::write(&path, LOG).unwrap();
        let state = state_for(&path);
        state.with_log(&path, |_| ()).unwrap();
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
        state.with_log(&path, |_| ()).unwrap();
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
        state.with_log(&state.log_path(), |_| ()).unwrap();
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

    #[test]
    fn invalid_settings_block_all_log_access() {
        use crate::{archive, commands, dto::*, first_start, input, report};

        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        let explicit = directory.path().join("explicit.txt");
        let default = directory.path().join(LOG_FILE_NAME);
        let explicit_hours = format!(
            "log-file = '{}'\n# one\n# two\nhours = 25\n",
            explicit.display()
        );
        let log_bytes = b"2026-11-26 08:30: arrived\n";
        for log in [&explicit, &default] {
            fs::write(log, log_bytes).unwrap();
        }
        let env = Env {
            home: directory.path(),
            var: &|name| (name == "GTIMELOG_HOME").then(|| directory.path().as_os_str().into()),
            is_dir: &Path::is_dir,
        };
        let now = chrono::NaiveDate::from_ymd_opt(2026, 11, 26)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        for bytes in [
            Some(explicit_hours.as_bytes()),
            Some(&b"hours = 25\n"[..]),
            Some(&b"name = [\n"[..]),
            Some(&b"name = '\xff'\n"[..]),
            Some(&b"log_file = '~/entries'\n"[..]),
            Some(&b"[extra]\nlog-file = '~/entries'\n"[..]),
            None,
        ] {
            if let Some(bytes) = bytes {
                fs::write(&path, bytes).unwrap();
            } else {
                fs::remove_file(&path).unwrap();
                fs::create_dir(&path).unwrap();
            }
            let state = AppState::new(Config::load(path.clone()));
            let startup = first_start::startup_state(&mut state.lock(), &env, || {
                panic!("attempted first-run import")
            });
            let StartupState::Recovery { error, .. } = startup else {
                panic!("expected recovery for {bytes:?}: {startup:?}")
            };
            if bytes == Some(explicit_hours.as_bytes()) {
                assert_eq!(error.field.as_deref(), Some("hours"));
                assert_eq!(error.line, Some(4));
            }
            assert!(state.lock().active_log_path().is_err());
            state.watch_log(|| panic!("blocked watcher emitted an event"));
            assert!(state.watcher.lock().unwrap().is_none());
            let errors = [
                commands::log_view_at(&state, &LogViewRequest::default(), now).unwrap_err(),
                commands::add_entry_at(
                    &state,
                    "Review",
                    || now,
                    |_| panic!("read before append while blocked"),
                )
                .unwrap_err(),
                input::suggestions(&state, "Review").unwrap_err(),
                input::history_step(&state, "", 0, 1).unwrap_err(),
                input::footer_at(&state, "2026-11-26", "", now).unwrap_err(),
                report::report_at(
                    &state,
                    ReportRequest {
                        range: ReportRangeView::Period {
                            period: PeriodView::Day,
                            date: None,
                        },
                        style: None,
                    },
                    now,
                )
                .unwrap_err(),
                report::export_report(&state, Some(directory.path().join("report.txt")), "report")
                    .unwrap_err(),
                archive::archive_preview_at(&state, now).unwrap_err(),
                archive::archive_old_entries_at(&state, now).unwrap_err(),
                archive::dismiss_interruption(&state).unwrap_err(),
                commands::open_active_log(&state, |_| panic!("opened a log while blocked"))
                    .unwrap_err(),
            ];
            for rejected in errors {
                assert_eq!(*rejected.message, error);
            }
            assert!(state.lock_cache().is_none());
            assert!(!directory.path().join("report.txt").exists());
            for log in [&explicit, &default] {
                assert_eq!(fs::read(log).unwrap(), log_bytes);
            }
            if let Some(bytes) = bytes {
                assert_eq!(fs::read(&path).unwrap(), bytes);
            }
        }
    }

    #[test]
    fn retry_revalidates_settings() {
        use crate::{commands, dto::StartupState, first_start};

        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        fs::write(&path, "hours = 25\n").unwrap();
        let state = AppState::new(Config::load(path.clone()));
        with_system_env(|env| {
            let first = first_start::startup_state(&mut state.lock(), env, || panic!("import"));
            assert!(matches!(first, StartupState::Recovery { .. }));
            fs::write(&path, "office-hours = 25\n").unwrap();
            let second = commands::retry_config(&state, env, || panic!("import"));
            let StartupState::Recovery { error, .. } = second else {
                panic!("expected the new settings error")
            };
            assert_eq!(error.field.as_deref(), Some("office-hours"));
            fs::write(&path, "hours = 6.5\n").unwrap();
            assert!(matches!(
                commands::retry_config(&state, env, || panic!("import")),
                StartupState::Ready { .. }
            ));
            assert_eq!(state.lock().settings.hours, 6.5);
        });
    }
}
