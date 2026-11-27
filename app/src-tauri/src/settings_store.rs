//! Reading and writing the settings file of rs-timelog.
//!
//! This is about the settings file only. The log file is never touched here.

use std::fmt::Display;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use tempfile::NamedTempFile;
use timelog_core::Settings;

/// What reading the settings file gave.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsLoad {
    /// There is no settings file.
    Missing,
    /// The settings of the file.
    Loaded(Settings),
    /// There is a file, but it cannot be used; says why.
    Invalid(String),
}

/// Reads the settings file at `path`, which is left as it is in every case.
pub fn load(path: &Path) -> SettingsLoad {
    let invalid = |why: &dyn Display| SettingsLoad::Invalid(format!("{}: {why}", path.display()));
    match fs::read_to_string(path) {
        Ok(content) => match Settings::from_toml(&content) {
            Ok(settings) => SettingsLoad::Loaded(settings),
            Err(error) => invalid(&error),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => SettingsLoad::Missing,
        Err(error) => invalid(&error),
    }
}

/// Writes the settings file at `path`, creating missing directories.
///
/// The settings are written to a temporary file next to it, which then takes
/// its place. So the file is complete at any time.
///
/// # Errors
///
/// Fails if a directory or the file cannot be written. An existing file is then
/// left as it is.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    // A bare file name has the empty path as its parent.
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(directory)?;
    // Dropping the temporary file removes it, should anything fail.
    let mut file = NamedTempFile::new_in(directory)?;
    file.write_all(settings.to_toml().as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    /// A temporary directory with a settings file containing `content`.
    fn settings_file(content: &[u8]) -> (TempDir, std::path::PathBuf) {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        fs::write(&path, content).unwrap();
        (directory, path)
    }

    /// The names of the files in a directory.
    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn changed() -> Settings {
        Settings {
            hours: 6.5,
            name: "Max".to_string(),
            ..Settings::default()
        }
    }

    #[test]
    fn missing_file_is_missing() {
        let directory = TempDir::new().unwrap();
        assert_eq!(
            load(&directory.path().join("settings.toml")),
            SettingsLoad::Missing
        );
        // Not even the directory has to exist.
        assert_eq!(
            load(&directory.path().join("none/settings.toml")),
            SettingsLoad::Missing
        );
        // Looking for the file does not create it.
        assert!(names(directory.path()).is_empty());
    }

    #[test]
    fn valid_file_loads() {
        let (_directory, path) = settings_file(b"hours = 6.5\nname = \"Max\"\n");
        assert_eq!(load(&path), SettingsLoad::Loaded(changed()));
    }

    #[test]
    fn invalid_settings_file_is_reported_and_kept() {
        let content = b"# mine\nhours = \"x\"\n";
        let (directory, path) = settings_file(content);
        let SettingsLoad::Invalid(message) = load(&path) else {
            panic!("the file was not reported as invalid");
        };
        // The message names the file and shows the offending line.
        assert!(message.contains(path.to_str().unwrap()), "{message}");
        assert!(message.contains("hours = \"x\""), "{message}");
        assert_eq!(fs::read(&path).unwrap(), content);
        assert_eq!(names(directory.path()), ["settings.toml"]);
    }

    #[test]
    fn file_that_is_not_utf8_is_invalid_and_kept() {
        let content = b"name = \"Zo\xEB\"\n";
        let (_directory, path) = settings_file(content);
        assert!(matches!(load(&path), SettingsLoad::Invalid(_)));
        assert_eq!(fs::read(&path).unwrap(), content);
    }

    #[test]
    fn file_that_cannot_be_read_is_invalid_not_missing() {
        // A directory where the file should be cannot be read as a file.
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        fs::create_dir(&path).unwrap();
        let SettingsLoad::Invalid(message) = load(&path) else {
            panic!("the directory was not reported as invalid");
        };
        assert!(message.contains(path.to_str().unwrap()), "{message}");
    }

    #[test]
    fn saved_settings_load_again_even_without_the_directory() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("config/app/settings.toml");
        save(&path, &changed()).unwrap();
        assert_eq!(load(&path), SettingsLoad::Loaded(changed()));
        assert_eq!(names(path.parent().unwrap()), ["settings.toml"]);
    }

    #[test]
    fn save_replaces_the_file_instead_of_writing_into_it() {
        let (directory, path) = settings_file(b"hours = 1\n");
        // A second name for the old file shows whether it was written to.
        let old = directory.path().join("old.toml");
        fs::hard_link(&path, &old).unwrap();
        save(&path, &changed()).unwrap();
        assert_eq!(fs::read(&old).unwrap(), b"hours = 1\n");
        assert_eq!(load(&path), SettingsLoad::Loaded(changed()));
        // No temporary file is left behind.
        assert_eq!(names(directory.path()), ["old.toml", "settings.toml"]);
    }

    #[test]
    fn failed_save_leaves_no_temporary_file() {
        // The file cannot replace a directory.
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        fs::create_dir(&path).unwrap();
        assert!(save(&path, &changed()).is_err());
        assert_eq!(names(directory.path()), ["settings.toml"]);
        assert!(path.is_dir());
    }
}
