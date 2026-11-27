//! What the app knows while it runs: its settings and where they came from.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use timelog_core::{Env, LOG_FILE_NAME, Settings, expand_tilde, gtimelog_dirs};

use crate::settings_store::{self, SettingsLoad};

/// The settings in use.
#[derive(Clone, Debug)]
pub struct Config {
    pub settings: Settings,
    /// The settings file, whether it exists or not.
    pub settings_path: PathBuf,
    /// Why the settings file cannot be used, if it cannot.
    pub settings_error: Option<String>,
}

impl Config {
    /// Reads the settings file at `settings_path`, which is never written here.
    /// Without a usable file the default settings are used.
    pub fn load(settings_path: PathBuf) -> Self {
        let (settings, settings_error) = match settings_store::load(&settings_path) {
            SettingsLoad::Loaded(settings) => (settings, None),
            SettingsLoad::Missing => (Settings::default(), None),
            SettingsLoad::Invalid(why) => (Settings::default(), Some(why)),
        };
        Self {
            settings,
            settings_path,
            settings_error,
        }
    }

    /// The log file: the one of the settings, or else the one gtimelog uses.
    pub fn log_path(&self) -> PathBuf {
        // Without a home directory, which a desktop session always has, the
        // paths below it become relative ones.
        let home = dirs::home_dir().unwrap_or_default();
        let env = Env {
            var: &|name| std::env::var_os(name),
            home: &home,
            is_dir: &Path::is_dir,
        };
        resolve_log_path(&self.settings, &env)
    }
}

/// The log file `settings` name, or else the one gtimelog uses in `env`.
///
/// As the settings file is written by hand, an empty `log-file` counts as unset
/// and a leading `~` stands for the home directory.
fn resolve_log_path(settings: &Settings, env: &Env) -> PathBuf {
    match &settings.log_file {
        Some(path) if !path.as_os_str().is_empty() => expand_tilde(path, env.home),
        _ => gtimelog_dirs(env).data_dir.join(LOG_FILE_NAME),
    }
}

/// The state shared by the commands.
pub struct AppState(Mutex<Config>);

impl AppState {
    pub fn new(config: Config) -> Self {
        Self(Mutex::new(config))
    }

    /// Exclusive access to the settings in use.
    pub fn lock(&self) -> MutexGuard<'_, Config> {
        // Nothing leaves the configuration half changed, so it stays usable
        // after a panic.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The log file in use.
    pub fn log_path(&self) -> PathBuf {
        self.lock().log_path()
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;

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

    #[test]
    fn loads_the_settings_file() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        fs::write(&path, "log-file = \"/data/log.txt\"\n").unwrap();
        let config = Config::load(path.clone());
        assert_eq!(config.settings_path, path);
        assert_eq!(config.settings_error, None);
        assert_eq!(config.log_path(), Path::new("/data/log.txt"));
        // The shared state answers alike.
        assert_eq!(AppState::new(config).log_path(), Path::new("/data/log.txt"));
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
    fn an_invalid_settings_file_gives_the_defaults_and_stays_as_it_is() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        let content = "log-file = \"/data/log.txt\"\nhours = \"x\"\n";
        fs::write(&path, content).unwrap();
        let config = Config::load(path.clone());
        assert_eq!(config.settings, Settings::default());
        assert!(
            config
                .settings_error
                .is_some_and(|error| error.contains("hours"))
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), content);
    }
}
