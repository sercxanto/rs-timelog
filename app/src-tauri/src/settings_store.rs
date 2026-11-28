//! Reading and writing the settings file of rs-timelog.
//!
//! This is about the settings file only. The log file is never touched here.

use std::fmt::Display;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;
use timelog_core::{LogFileEntry, Settings, salvage_log_file};

/// How many symbolic links in a row are followed, as many as Linux does.
const MAX_LINKS: usize = 40;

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
    load_with_log_file(path).0
}

/// Like [`load`], and says what the file tells about the log file, which is of
/// use even if the file cannot be used otherwise.
pub fn load_with_log_file(path: &Path) -> (SettingsLoad, LogFileEntry) {
    let invalid = |why: &dyn Display| SettingsLoad::Invalid(format!("{}: {why}", path.display()));
    match fs::read_to_string(path) {
        Ok(content) => match Settings::from_toml(&content) {
            Ok(settings) => {
                let entry = settings
                    .log_file
                    .clone()
                    .map_or(LogFileEntry::Absent, LogFileEntry::Path);
                (SettingsLoad::Loaded(settings), entry)
            }
            Err(error) => (invalid(&error), salvage_log_file(&content)),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            (SettingsLoad::Missing, LogFileEntry::Absent)
        }
        // Whatever the file says about the log file is not known.
        Err(error) => (invalid(&error), LogFileEntry::Unreadable),
    }
}

/// Writes the settings file at `path`, creating missing directories. If `path`
/// is a symbolic link, the file it leads to is written and the link stays.
///
/// The settings are written to a temporary file next to that file, which then
/// takes its place. So the file is complete at any time.
///
/// # Errors
///
/// Fails if a directory or the file cannot be written. An existing file is then
/// left as it is.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    let path = &link_target(path)?;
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

/// The file that writing to `path` goes to: `path` itself, or what it leads to
/// if it is a symbolic link. That file need not exist yet.
fn link_target(path: &Path) -> io::Result<PathBuf> {
    let mut path = path.to_path_buf();
    for _ in 0..=MAX_LINKS {
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_symlink() => {
                let target = fs::read_link(&path)?;
                // A relative target starts at the directory of its link.
                path = path.parent().unwrap_or(Path::new("")).join(target);
            }
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(path),
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("too many levels of symbolic links"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    /// A temporary directory with a settings file containing `content`.
    fn settings_file(content: &[u8]) -> (TempDir, PathBuf) {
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
    fn says_what_the_file_tells_about_the_log_file() {
        let named = || LogFileEntry::Path(PathBuf::from("/data/log.txt"));
        for (content, usable, entry) in [
            (&b"log-file = \"/data/log.txt\"\n"[..], true, named()),
            (b"hours = 5\n", true, LogFileEntry::Absent),
            (
                b"log-file = \"/data/log.txt\"\nhours = 30\n",
                false,
                named(),
            ),
            (b"hours = 30\n", false, LogFileEntry::Absent),
            (b"log-file = 5\n", false, LogFileEntry::Unreadable),
            // A file that cannot be read as text, whatever its lines say.
            (
                b"log-file = \"/data/log.txt\"\nname = \"Zo\xEB\"\n",
                false,
                LogFileEntry::Unreadable,
            ),
            // UTF-16 with a byte order mark.
            (b"\xFF\xFEh\0", false, LogFileEntry::Unreadable),
        ] {
            let (_directory, path) = settings_file(content);
            let shown = String::from_utf8_lossy(content);
            let (loaded, found) = load_with_log_file(&path);
            assert_eq!(matches!(loaded, SettingsLoad::Loaded(_)), usable, "{shown}");
            assert_eq!(loaded, load(&path), "{shown}");
            assert_eq!(found, entry, "{shown}");
            assert_eq!(fs::read(&path).unwrap(), content);
        }
    }

    #[test]
    fn a_missing_file_has_no_log_file_entry_an_unreadable_one_may() {
        let directory = TempDir::new().unwrap();
        let path = directory.path().join("settings.toml");
        assert_eq!(
            load_with_log_file(&path),
            (SettingsLoad::Missing, LogFileEntry::Absent)
        );
        fs::create_dir(&path).unwrap();
        assert_eq!(load_with_log_file(&path).1, LogFileEntry::Unreadable);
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

    /// Tests of a settings file that is a symbolic link.
    #[cfg(unix)]
    mod linked {
        use std::os::unix::fs::symlink;

        use super::*;

        /// Whether `path` is still a symbolic link to `target`.
        fn links_to(path: &Path, target: &str) -> bool {
            fs::read_link(path).is_ok_and(|found| found == Path::new(target))
        }

        #[test]
        fn save_writes_to_the_target_and_keeps_the_link() {
            let (directory, path) = settings_file(b"hours = 1\n");
            let link = directory.path().join("link.toml");
            symlink(&path, &link).unwrap();
            save(&link, &changed()).unwrap();
            assert!(links_to(&link, path.to_str().unwrap()));
            assert_eq!(load(&path), SettingsLoad::Loaded(changed()));
            assert_eq!(names(directory.path()), ["link.toml", "settings.toml"]);
        }

        #[test]
        fn a_chain_of_relative_links_is_followed_to_a_target_still_missing() {
            let directory = TempDir::new().unwrap();
            let config = directory.path().join("config");
            fs::create_dir(&config).unwrap();
            // Relative targets start at the directory of their link.
            let first = config.join("settings.toml");
            let second = config.join("second.toml");
            symlink("second.toml", &first).unwrap();
            symlink("../dotfiles/settings.toml", &second).unwrap();
            assert_eq!(load(&first), SettingsLoad::Missing);

            save(&first, &changed()).unwrap();

            assert!(links_to(&first, "second.toml"));
            assert!(links_to(&second, "../dotfiles/settings.toml"));
            let target = directory.path().join("dotfiles/settings.toml");
            assert!(target.symlink_metadata().unwrap().is_file());
            assert_eq!(load(&first), SettingsLoad::Loaded(changed()));
            assert_eq!(names(&config), ["second.toml", "settings.toml"]);
        }

        #[test]
        fn links_in_a_circle_are_an_error_and_stay() {
            let directory = TempDir::new().unwrap();
            let first = directory.path().join("a.toml");
            let second = directory.path().join("b.toml");
            symlink("b.toml", &first).unwrap();
            symlink("a.toml", &second).unwrap();
            assert!(save(&first, &changed()).is_err());
            assert!(links_to(&first, "b.toml"));
            assert!(links_to(&second, "a.toml"));
            assert_eq!(names(directory.path()), ["a.toml", "b.toml"]);
        }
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
