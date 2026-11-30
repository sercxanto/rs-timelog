//! Reading and writing the settings file of rs-timelog.
//!
//! This is about the settings file only. The log file is never touched here.

use same_file::Handle;
use std::fmt::Display;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use toml_edit::DocumentMut;

use tempfile::NamedTempFile;
use timelog_core::settings::LogPathError;
use timelog_core::{LogFileEntry, Settings, salvage_log_file};

use crate::dto::{MessageCode as Code, MessageView, PreferenceFailure};

/// What reading the settings file gave.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsLoad {
    /// There is no settings file.
    Missing,
    /// The settings of the file.
    Loaded(Settings),
    /// There is a file, but it cannot be used; says why.
    Invalid(PreferenceFailure),
}

/// Reads the settings file at `path`, which is left as it is in every case.
pub fn load(path: &Path) -> SettingsLoad {
    load_with_log_file(path).0
}

/// Like [`load`], and says what the file tells about the log file, which is of
/// use even if the file cannot be used otherwise.
pub fn load_with_log_file(path: &Path) -> (SettingsLoad, LogFileEntry) {
    let (load, entry, _) = read_document(path);
    (load, entry)
}

/// Read the active configuration and its editable revision from the same bytes.
pub(crate) fn read_document(path: &Path) -> (SettingsLoad, LogFileEntry, Option<SettingsDocument>) {
    let invalid = |error: io::Error| {
        SettingsLoad::Invalid(specific_issue(&error).cloned().unwrap_or_else(|| {
            PreferenceFailure {
                message: format!("{}: {error}", path.display()),
                localized: MessageView::new(Code::SettingsRead)
                    .with_path(path.display())
                    .with_detail(error),
            }
        }))
    };
    let original = match Snapshot::read(path) {
        Ok(original) => original,
        Err(error) => return (invalid(error), LogFileEntry::Unreadable, None),
    };
    let (load, entry) = if let Some(snapshot) = &original {
        let entry = match checked_log_entry(path, &snapshot.content) {
            Ok(entry) => entry,
            Err(e) => return (invalid(e), LogFileEntry::Unreadable, None),
        };
        match parse_settings(path, &snapshot.content) {
            Ok(settings) => (SettingsLoad::Loaded(settings), entry),
            Err(e) => return (invalid(e), entry, None),
        }
    } else {
        (SettingsLoad::Missing, LogFileEntry::Absent)
    };
    (
        load,
        entry,
        Some(SettingsDocument {
            path: path.to_owned(),
            original,
        }),
    )
}

fn checked_log_entry(settings: &Path, content: &str) -> io::Result<LogFileEntry> {
    let entry = salvage_log_file(content);
    match &entry {
        LogFileEntry::Path(path) => {
            timelog_core::settings::resolve_override(path, &dirs::home_dir().unwrap_or_default())
                .map_err(|error| invalid_issue(log_path_issue(error, path, Some(settings))))?;
        }
        LogFileEntry::Unreadable => {
            let message = "ambiguous or unreadable log-file (check log_file and nested keys)";
            let localized =
                MessageView::new(Code::SettingsLogFileUnclear).with_path(settings.display());
            let localized = match toml_edit::Document::parse(content) {
                Ok(document) if document.get("log_file").is_some() => {
                    localized.with_field("log_file")
                }
                Ok(document) if document.get("log-file").is_some() => {
                    localized.with_field("log-file")
                }
                Ok(_) => localized,
                Err(error) => {
                    let field = error
                        .span()
                        .and_then(|span| field_at(content, span.start))
                        .filter(|field| matches!(field.as_str(), "log-file" | "log_file"));
                    let mut diagnostic = localized.with_detail(error);
                    diagnostic.field = field;
                    diagnostic
                }
            };
            return Err(invalid_issue(PreferenceFailure {
                message: format!("{}: {message}", settings.display()),
                localized,
            }));
        }
        LogFileEntry::Absent => {}
    }
    Ok(entry)
}

pub(crate) fn log_path_issue(
    error: LogPathError,
    path: &Path,
    settings: Option<&Path>,
) -> PreferenceFailure {
    let code = match error {
        LogPathError::NotUnicode => Code::LogPathNotUnicode,
        LogPathError::ControlCharacters => Code::LogPathControl,
        LogPathError::NotAbsolute => Code::LogPathNotAbsolute,
    };
    let value = if error == LogPathError::ControlCharacters {
        path.to_string_lossy().escape_debug().to_string()
    } else {
        path.display().to_string()
    };
    let mut localized = MessageView::new(code)
        .with_field("log-file")
        .with_value(value);
    let mut message = format!("{error}: {path:?}");
    if let Some(settings) = settings {
        localized = localized.with_path(settings.display());
        message = format!("{}: {message}", settings.display());
    }
    PreferenceFailure { message, localized }
}

pub(crate) fn specific_issue(error: &io::Error) -> Option<&PreferenceFailure> {
    error.get_ref()?.downcast_ref()
}

fn parse_settings(path: &Path, content: &str) -> io::Result<Settings> {
    Settings::from_toml(content).map_err(|error| {
        let field = error.span().and_then(|span| field_at(content, span.start));
        let localized = if let Some(field) = field {
            MessageView::new(Code::SettingsInvalidField).with_field(field)
        } else {
            MessageView::new(Code::SettingsInvalidDocument)
        };
        invalid_issue(PreferenceFailure {
            message: format!("{}: {error}", path.display()),
            localized: localized.with_path(path.display()).with_detail(error),
        })
    })
}

fn field_at(content: &str, offset: usize) -> Option<String> {
    if let Ok(document) = toml_edit::Document::parse(content) {
        return document.iter().find_map(|(key, item)| {
            let start = document.key(key)?.span()?.start;
            let end = item.span()?.end;
            (start <= offset && offset < end).then(|| key.to_owned())
        });
    }
    // A syntax error can still identify a top-level assignment on its line if the
    // preceding lines form complete TOML and do not open a table.
    let before = content.get(..offset)?;
    let (prefix, line) = before.rsplit_once('\n').unwrap_or(("", before));
    let earlier = toml_edit::Document::parse(prefix).ok()?;
    if earlier
        .iter()
        .any(|(_, item)| item.is_table() || item.is_array_of_tables())
    {
        return None;
    }
    let (key, _) = line.split_once('=')?;
    let key = key
        .trim()
        .trim_start_matches('\u{feff}')
        .parse::<toml_edit::Key>()
        .ok()?;
    Some(key.get().to_owned())
}

#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    target: PathBuf,
    identity: Handle,
    content: String,
}

impl Snapshot {
    fn read(path: &Path) -> io::Result<Option<Self>> {
        match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => {
                other?;
            }
        }
        let target = fs::canonicalize(path)?;
        if fs::metadata(&target)?.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::IsADirectory,
                target.display().to_string(),
            ));
        }
        let mut file = fs::File::open(&target)?;
        let identity = Handle::from_file(file.try_clone()?)?;
        let mut content = String::new();
        file.read_to_string(&mut content)?;
        Ok(Some(Self {
            target,
            identity,
            content,
        }))
    }
}

/// The exact file and bytes present when an edit started.
#[derive(Debug)]
pub struct SettingsDocument {
    path: PathBuf,
    original: Option<Snapshot>,
}

fn invalid_issue(issue: PreferenceFailure) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, issue)
}

fn invalid(error: impl Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

fn parse_doc(text: &str) -> io::Result<DocumentMut> {
    text.parse().map_err(invalid)
}

/// Replace only the original token ranges. Reprinting even a lossless TOML
/// tree would normalize the BOM and CRLF in untouched parts of the document.
fn edit_document(source: &str, before: &DocumentMut, after: &DocumentMut) -> io::Result<String> {
    let doc = toml_edit::Document::parse(source).map_err(invalid)?;
    let mut edits = Vec::new();
    let mut added = String::new();
    let newline = if source.lines().next().is_some()
        && source
            .split_once('\n')
            .is_some_and(|(first, _)| first.ends_with('\r'))
    {
        "\r\n"
    } else {
        "\n"
    };
    for (key, value) in after.iter() {
        if before.get(key).map(ToString::to_string) == Some(value.to_string()) {
            continue;
        }
        let text = value.to_string();
        if let Some(span) = doc.get(key).and_then(|item| item.span()) {
            edits.push((span, text.trim().to_owned()));
        } else {
            added.push_str(&format!("{key} = {}{newline}", text.trim()));
        }
    }
    for (key, _) in before.iter() {
        if !after.contains_key(key) {
            let key_start = doc
                .key(key)
                .and_then(|k| k.span())
                .ok_or_else(|| invalid("missing TOML key span"))?
                .start;
            let value_end = doc[key]
                .span()
                .ok_or_else(|| invalid("missing TOML value span"))?
                .end;
            edits.push((key_start..value_end, String::new()));
        }
    }
    edits.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
    let mut result = source.to_owned();
    for (span, replacement) in edits {
        result.replace_range(span, &replacement);
    }
    let start = if source.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    result.insert_str(start, &added);
    Ok(result)
}

impl SettingsDocument {
    pub fn open(path: &Path) -> io::Result<Self> {
        let original = Snapshot::read(path)?;
        if let Some(file) = &original {
            checked_log_entry(path, &file.content)?;
            parse_settings(path, &file.content)?;
        }
        Ok(Self {
            path: path.to_owned(),
            original,
        })
    }

    pub fn is_missing(&self) -> bool {
        self.original.is_none()
    }

    pub fn settings(&self) -> io::Result<Settings> {
        self.original
            .as_ref()
            .map_or(Ok(Settings::default()), |file| {
                parse_settings(&self.path, &file.content)
            })
    }

    pub fn unknown_keys(&self) -> io::Result<Vec<String>> {
        let Some(file) = &self.original else {
            return Ok(vec![]);
        };
        let defaults = parse_doc(&Settings::default().to_toml().map_err(invalid)?)?;
        Ok(parse_doc(&file.content)?
            .iter()
            .filter(|(key, _)| {
                !defaults.contains_key(key) && !matches!(*key, "log-file" | "language")
            })
            .map(|(key, _)| match key {
                "gtk-completion" => format!("{key} (rs-timelog: completion)"),
                _ if defaults.contains_key(&key.replace('_', "-")) => {
                    format!("{key} (rs-timelog: {})", key.replace('_', "-"))
                }
                _ => key.to_owned(),
            })
            .collect())
    }

    /// Save only changed fields, provided the opened file is still current.
    /// Both resolved log paths (before and after editing) are protected.
    pub fn save(self, settings: &Settings, env: &timelog_core::Env) -> io::Result<()> {
        Self::save_open(&mut Some(self), settings, env)
    }

    /// Retain the opening snapshot on pre-commit failures for a corrected draft.
    pub(crate) fn save_open(
        document: &mut Option<Self>,
        settings: &Settings,
        env: &timelog_core::Env,
    ) -> io::Result<()> {
        let opened = document.as_ref().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "reload settings before saving",
            )
        })?;
        let old = opened.settings()?;
        let old_log = crate::state::resolve_log_path(&old, env);
        let new_log = crate::state::resolve_log_path(settings, env);
        if let Some(path) = &settings.log_file {
            timelog_core::settings::resolve_override(path, env.home)
                .map_err(|error| invalid_issue(log_path_issue(error, path, Some(&opened.path))))?;
        }
        ensure_distinct(&opened.path, &old_log)?;
        ensure_distinct(&opened.path, &new_log)?;
        let serialized = settings.to_toml().map_err(invalid)?;
        let text = if let Some(file) = &opened.original {
            if old == *settings {
                opened.check_current()?;
                return Ok(());
            }
            let before = parse_doc(&old.to_toml().map_err(invalid)?)?;
            let after = parse_doc(&serialized)?;
            edit_document(&file.content, &before, &after)?
        } else {
            serialized
        };
        parse_settings(&opened.path, &text)?;
        let target = opened
            .original
            .as_ref()
            .map_or_else(|| opened.path.clone(), |f| f.target.clone());
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent)?;
        let mut temp = NamedTempFile::new_in(parent)?;
        temp.write_all(text.as_bytes())?;
        temp.as_file().sync_all()?;
        ensure_distinct(&opened.path, &old_log)?;
        ensure_distinct(&opened.path, &new_log)?;
        opened.check_current()?;
        // MoveFileExW cannot replace the existing destination while our own
        // snapshot still holds it open. Keep both identities alive through
        // the final comparison, then release the snapshot before renaming.
        let existing = opened.original.is_some();
        drop(document.take());
        if existing {
            temp.persist(target)?;
        } else {
            temp.persist_noclobber(target)?;
        }
        Ok(())
    }

    pub(crate) fn check_current(&self) -> io::Result<()> {
        match Snapshot::read(&self.path) {
            Ok(current) if current == self.original => return Ok(()),
            Ok(_) => {}
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::InvalidData
                        | io::ErrorKind::NotFound
                        | io::ErrorKind::IsADirectory
                        | io::ErrorKind::NotADirectory
                ) => {}
            Err(e) => return Err(e),
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            PreferenceFailure {
                message: format!(
                    "{} changed; reload settings before saving",
                    self.path.display()
                ),
                localized: MessageView::new(Code::PreferenceConflict)
                    .with_path(self.path.display()),
            },
        ))
    }
}

pub fn ensure_distinct(settings: &Path, log: &Path) -> io::Result<()> {
    let same = match same_file::is_same_file(settings, log) {
        Ok(result) => result,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            settings == log || crate::report::is_log_path(settings, log.to_owned())?
        }
        Err(e) => return Err(e),
    };
    if same {
        return Err(invalid_issue(PreferenceFailure {
            message: format!(
                "settings and log refer to the same file: {}",
                settings.display()
            ),
            localized: MessageView::new(Code::SettingsLogAlias)
                .with_field("log-file")
                .with_path(settings.display())
                .with_value(log.display().to_string()),
        }));
    }
    Ok(())
}

#[cfg(test)]
fn test_env(path: &Path) -> timelog_core::Env<'_> {
    timelog_core::Env {
        home: path.parent().unwrap(),
        var: &|_| None,
        is_dir: &|_| false,
    }
}

#[cfg(test)]
fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    SettingsDocument::open(path)?.save(settings, &test_env(path))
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
    fn an_edit_preserves_unrelated_bytes_and_a_noop_preserves_every_byte() {
        let original = "# mine\nhours  =  7 # daily\nlog-file = '~/entries'\nvirtual_midnight = '05:00'\n[extension]\nx = 3\n";
        let (_dir, path) = settings_file(original.as_bytes());
        let SettingsLoad::Loaded(mut settings) = load(&path) else {
            panic!()
        };
        save(&path, &settings).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        settings.hours = 6.5;
        save(&path, &settings).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            original.replace("  7", "  6.5")
        );
    }

    #[test]
    fn external_changes_replacements_and_concurrent_creation_conflict() {
        let (_dir, path) = settings_file(b"hours = 7\n");
        for replace in [false, true] {
            let document = SettingsDocument::open(&path).unwrap();
            if replace {
                let bytes = fs::read(&path).unwrap();
                fs::rename(&path, path.with_extension("old")).unwrap();
                fs::write(&path, bytes).unwrap();
            } else {
                fs::write(&path, b"# changed elsewhere\n").unwrap();
            }
            let external = fs::read(&path).unwrap();
            assert!(document.save(&changed(), &test_env(&path)).is_err());
            assert_eq!(fs::read(&path).unwrap(), external);
        }
        let new_path = path.with_extension("new");
        let missing = SettingsDocument::open(&new_path).unwrap();
        fs::write(&new_path, b"# concurrent").unwrap();
        assert!(missing.save(&changed(), &test_env(&path)).is_err());
        assert_eq!(fs::read(new_path).unwrap(), b"# concurrent");
    }

    #[test]
    fn foreign_keys_are_named_and_known_spellings_have_suggestions() {
        let (_dir, path) = settings_file(
            b"virtual_midnight = '03:00'\ngtk-completion = false\n[extension]\nvalue = 1",
        );
        let warnings = SettingsDocument::open(&path)
            .unwrap()
            .unknown_keys()
            .unwrap();
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("virtual_midnight") && w.contains("virtual-midnight"))
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("gtk-completion") && w.contains("rs-timelog: completion"))
        );
        assert!(warnings.contains(&"extension".to_owned()));
    }

    #[test]
    fn invalid_path_or_settings_log_alias_keeps_both_files() {
        let (dir, path) = settings_file(b"hours = 7\n");
        let alias = dir.path().join("log");
        fs::hard_link(&path, &alias).unwrap();
        for log_file in [alias.clone(), PathBuf::from("relative")] {
            let draft = Settings {
                log_file: Some(log_file),
                ..changed()
            };
            assert!(
                SettingsDocument::open(&path)
                    .unwrap()
                    .save(&draft, &test_env(&path))
                    .is_err()
            );
            assert_eq!(fs::read(&path).unwrap(), b"hours = 7\n");
            assert_eq!(fs::read(&alias).unwrap(), b"hours = 7\n");
        }
    }

    #[cfg(unix)]
    #[test]
    fn new_settings_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("settings.toml");
        save(&path, &changed()).unwrap();
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn relative_paths_require_manual_correction() {
        let original = b"log-file = 'relative/log'\n";
        let (_dir, path) = settings_file(original);
        let (loaded, entry) = load_with_log_file(&path);
        assert!(matches!(loaded, SettingsLoad::Invalid(_)));
        assert_eq!(entry, LogFileEntry::Unreadable);
        assert!(SettingsDocument::open(&path).is_err());
        assert_eq!(fs::read(path).unwrap(), original);
    }

    #[test]
    fn editing_one_value_preserves_a_bom_and_crlf() {
        let original = "\u{feff}# mine\r\nhours = 7 # daily\r\n";
        let (_dir, path) = settings_file(original.as_bytes());
        let doc = SettingsDocument::open(&path).unwrap();
        let mut settings = doc.settings().unwrap();
        settings.hours = 5.5;
        doc.save(&settings, &test_env(&path)).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            original.replace("7", "5.5")
        );
    }

    #[test]
    fn separate_existing_files_with_case_only_name_differences_are_usable() {
        let (dir, path) = settings_file(b"hours = 7\n");
        let log = dir.path().join("SETTINGS.toml");
        if log.exists() {
            return;
        } // This filesystem folds case.
        fs::write(&log, b"synthetic log").unwrap();
        ensure_distinct(&path, &log).unwrap();
        let draft = Settings {
            log_file: Some(log.clone()),
            ..changed()
        };
        save(&path, &draft).unwrap();
        assert_eq!(fs::read(log).unwrap(), b"synthetic log");
        assert_eq!(load(&path), SettingsLoad::Loaded(draft));
    }

    #[cfg(unix)]
    #[test]
    fn checking_a_revision_preserves_the_read_error_kind() {
        use std::os::unix::fs::PermissionsExt;
        let (_dir, path) = settings_file(b"hours = 7");
        let doc = SettingsDocument::open(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::File::open(&path).is_err() {
            assert_eq!(
                doc.check_current().unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
        }
    }

    #[test]
    fn unreadable_external_replacement_names_path_and_requests_reload() {
        let (_dir, path) = settings_file(b"hours = 7\n");
        let doc = SettingsDocument::open(&path).unwrap();
        fs::write(&path, [0xff]).unwrap();
        let error = doc
            .save(&changed(), &test_env(&path))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("reload") && error.contains(path.to_str().unwrap()),
            "{error}"
        );
        assert_eq!(fs::read(&path).unwrap(), [0xff]);
        #[cfg(unix)]
        {
            fs::write(&path, b"hours = 7\n").unwrap();
            let doc = SettingsDocument::open(&path).unwrap();
            fs::remove_file(&path).unwrap();
            std::os::unix::fs::symlink("absent", &path).unwrap();
            let error = doc
                .save(&changed(), &test_env(&path))
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("reload") && error.contains(path.to_str().unwrap()),
                "{error}"
            );
            assert_eq!(fs::read_link(path).unwrap(), Path::new("absent"));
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
        assert!(
            message.message.contains(path.to_str().unwrap()),
            "{message}"
        );
        assert!(message.message.contains("hours = \"x\""), "{message}");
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
        assert!(
            message.message.contains(path.to_str().unwrap()),
            "{message}"
        );
    }

    #[test]
    fn says_what_the_file_tells_about_the_log_file() {
        let named = || LogFileEntry::Path(PathBuf::from("~/data/log.txt"));
        for (content, usable, entry) in [
            (&b"log-file = \"~/data/log.txt\"\n"[..], true, named()),
            (b"hours = 5\n", true, LogFileEntry::Absent),
            (
                b"log-file = \"~/data/log.txt\"\nhours = 30\n",
                false,
                named(),
            ),
            (b"hours = 30\n", false, LogFileEntry::Absent),
            (b"log-file = 5\n", false, LogFileEntry::Unreadable),
            // A file that cannot be read as text, whatever its lines say.
            (
                b"log-file = \"~/data/log.txt\"\nname = \"Zo\xEB\"\n",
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
        fn a_dangling_chain_of_relative_links_is_reported_and_preserved() {
            let directory = TempDir::new().unwrap();
            let config = directory.path().join("config");
            fs::create_dir(&config).unwrap();
            // Relative targets start at the directory of their link.
            let first = config.join("settings.toml");
            let second = config.join("second.toml");
            symlink("second.toml", &first).unwrap();
            symlink("../dotfiles/settings.toml", &second).unwrap();
            assert!(matches!(load(&first), SettingsLoad::Invalid(_)));

            assert!(save(&first, &changed()).is_err());

            assert!(links_to(&first, "second.toml"));
            assert!(links_to(&second, "../dotfiles/settings.toml"));
            let target = directory.path().join("dotfiles/settings.toml");
            assert!(!target.exists());
            assert!(matches!(load(&first), SettingsLoad::Invalid(_)));
            assert_eq!(names(&config), ["second.toml", "settings.toml"]);
        }

        #[test]
        fn temporary_file_creation_failure_preserves_opened_settings_and_link() {
            use std::os::unix::fs::PermissionsExt;
            let (dir, target) = settings_file(b"hours = 7\n");
            let link = dir.path().join("linked.toml");
            symlink(&target, &link).unwrap();
            let doc = SettingsDocument::open(&link).unwrap();
            let active = doc.settings().unwrap();
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
            if NamedTempFile::new_in(dir.path()).is_ok() {
                fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
                return; // A privileged test process can bypass directory permissions.
            }
            let result = doc.save(&changed(), &test_env(&link));
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
            assert_eq!(load(&link), SettingsLoad::Loaded(active));
            assert_eq!(fs::read_link(link).unwrap(), target);
            assert_eq!(fs::read(target).unwrap(), b"hours = 7\n");
            assert_eq!(names(dir.path()), ["linked.toml", "settings.toml"]);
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
