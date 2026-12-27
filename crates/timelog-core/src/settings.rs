//! The settings of rs-timelog and their TOML file format.
//!
//! Where gtimelog has the same setting, the name, the default and the allowed
//! values are those of its GSettings schema `org.gtimelog`.

use std::error::Error;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use chrono::NaiveTime;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::time::{DEFAULT_VIRTUAL_MIDNIGHT, format_hhmm, parse_hhmm};

/// What `hours` and `office_hours` may be.
const HOURS_RANGE: RangeInclusive<f64> = 0.0..=24.0;

/// The values `log_order` may have.
const LOG_ORDERS: [&str; 4] = ["start-time", "name", "duration", "task-list"];

/// What `archive-months` may be.
const ARCHIVE_MONTHS_RANGE: RangeInclusive<u32> = 1..=99;

/// How many complete months before the current one stay in the log file, unless
/// the settings say otherwise.
pub const DEFAULT_ARCHIVE_MONTHS: u32 = 2;

/// The name of the folder for archived months next to the log file, unless the
/// settings name another one.
pub const ARCHIVE_FOLDER_NAME: &str = "archive";

/// The key of the log file in a settings file.
const LOG_FILE_KEY: &str = "log-file";

/// How much detail the main window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DetailLevel {
    /// Every entry, in the order of time.
    #[default]
    Chronological,
    /// Entries with the same title added up.
    Grouped,
    /// Categories added up.
    Summary,
}

/// How reports are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReportStyle {
    /// One list of everything.
    #[default]
    Plain,
    /// Sorted by category.
    Categorized,
}

/// The settings of rs-timelog.
///
/// In the file every setting is optional and unknown keys are ignored.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct Settings {
    /// Hours of work to reach per day.
    #[serde(deserialize_with = "hours")]
    pub hours: f64,
    /// Hours to be present per day, breaks included.
    #[serde(deserialize_with = "hours")]
    pub office_hours: f64,
    /// Time of day at which a new day starts, written as `"HH:MM"`.
    #[serde(with = "hhmm")]
    pub virtual_midnight: NaiveTime,
    /// How much detail the main window shows.
    pub detail_level: DetailLevel,
    /// Order of tasks and groups: `start-time`, `name`, `duration` or
    /// `task-list`.
    #[serde(deserialize_with = "log_order")]
    pub log_order: String,
    /// How reports are laid out.
    pub report_style: ReportStyle,
    /// Name in the heading of reports, empty for none.
    pub name: String,
    /// Whether the entry field completes what is typed.
    pub completion: bool,
    /// The log file, if it is not where gtimelog has it.
    #[serde(deserialize_with = "log_path")]
    pub log_file: Option<PathBuf>,
    /// Language of the user interface, if not that of the system.
    pub language: Option<String>,
    /// Whether closing the window leaves the program running in the tray.
    pub close_to_tray: bool,
    /// Whether old months can be moved out of the log file into the archive.
    pub archive: bool,
    /// The folder for archived months, if it is not [`ARCHIVE_FOLDER_NAME`]
    /// next to the log file.
    #[serde(deserialize_with = "archive_folder")]
    pub archive_folder: Option<PathBuf>,
    /// How many complete months before the current one stay in the log file,
    /// from 1 to 99.
    #[serde(deserialize_with = "archive_months")]
    pub archive_months: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hours: 8.0,
            office_hours: 9.0,
            virtual_midnight: DEFAULT_VIRTUAL_MIDNIGHT,
            detail_level: DetailLevel::default(),
            log_order: LOG_ORDERS[0].to_string(),
            report_style: ReportStyle::default(),
            name: String::new(),
            completion: true,
            log_file: None,
            language: None,
            close_to_tray: false,
            archive: false,
            archive_folder: None,
            archive_months: DEFAULT_ARCHIVE_MONTHS,
        }
    }
}

impl Settings {
    /// Reads the contents of a settings file.
    pub fn from_toml(s: &str) -> Result<Settings, SettingsError> {
        toml::from_str(s).map_err(SettingsError)
    }

    /// The contents of a settings file with these settings.
    ///
    /// What is written can be read again: a value that [`Settings::from_toml`]
    /// would refuse is an error here, which names the setting.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        use serde::ser::Error as _;

        let refuse = |setting: &str, expected: &str| {
            Err(toml::ser::Error::custom(format!("{setting}: {expected}")))
        };
        for (setting, value) in [("hours", self.hours), ("office-hours", self.office_hours)] {
            if valid_hours(value).is_none() {
                return refuse(setting, "expected a number between 0 and 24");
            }
        }
        if valid_log_order(&self.log_order).is_none() {
            return refuse(
                "log-order",
                &format!("expected one of: {}", LOG_ORDERS.join(", ")),
            );
        }
        if valid_archive_months(self.archive_months).is_none() {
            return refuse("archive-months", "expected a whole number between 1 and 99");
        }
        for (setting, path) in [
            (LOG_FILE_KEY, &self.log_file),
            ("archive-folder", &self.archive_folder),
        ] {
            let has_control = path
                .as_ref()
                .is_some_and(|path| path.to_string_lossy().chars().any(char::is_control));
            if has_control {
                return refuse(setting, "contains control characters");
            }
        }
        toml::to_string(self)
    }
}

/// Why the contents of a settings file cannot be used.
#[derive(Debug)]
pub struct SettingsError(toml::de::Error);

impl fmt::Display for SettingsError {
    /// Says what is wrong and shows the line where it is.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl Error for SettingsError {}

impl SettingsError {
    /// Byte range of the issue, when supplied by the TOML parser.
    pub fn span(&self) -> Option<std::ops::Range<usize>> {
        self.0.span()
    }
}

/// The offending log setting in parseable TOML, displayed as a dotted key.
pub fn log_file_issue_field(content: &str) -> Option<String> {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    invalid_log_file_key(&toml::from_str(content).ok()?)
}

fn invalid_log_file_key(table: &toml::Table) -> Option<String> {
    if table.contains_key("log_file") {
        return Some("log_file".into());
    }
    child_log_file_key(table).or_else(|| {
        table
            .get(LOG_FILE_KEY)
            .filter(|value| !value.is_str())
            .map(|_| LOG_FILE_KEY.into())
    })
}

fn child_log_file_key(table: &toml::Table) -> Option<String> {
    table.iter().find_map(|(key, value)| {
        nested_log_file_key(value).map(|child| {
            let key = if !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                key.to_owned()
            } else {
                toml::Value::String(key.to_owned()).to_string()
            };
            let separator = if child.starts_with('[') { "" } else { "." };
            format!("{key}{separator}{child}")
        })
    })
}

fn nested_log_file_key(value: &toml::Value) -> Option<String> {
    match value {
        toml::Value::Table(table) => [LOG_FILE_KEY, "log_file"]
            .into_iter()
            .find(|key| table.contains_key(*key))
            .map(str::to_owned)
            .or_else(|| child_log_file_key(table)),
        toml::Value::Array(items) => items.iter().enumerate().find_map(|(index, value)| {
            nested_log_file_key(value).map(|child| {
                let separator = if child.starts_with('[') { "" } else { "." };
                format!("[{index}]{separator}{child}")
            })
        }),
        _ => None,
    }
}

pub(crate) fn valid_hours(hours: f64) -> Option<f64> {
    // NaN is in no range.
    HOURS_RANGE.contains(&hours).then_some(hours)
}

/// `order`, if it is a known order of the log view.
pub(crate) fn valid_log_order(order: &str) -> Option<&str> {
    LOG_ORDERS.contains(&order).then_some(order)
}

/// `months`, if it is a possible number of months to keep when archiving.
pub fn valid_archive_months(months: u32) -> Option<u32> {
    ARCHIVE_MONTHS_RANGE.contains(&months).then_some(months)
}

fn hours<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
    let hours = f64::deserialize(deserializer)?;
    valid_hours(hours).ok_or_else(|| D::Error::custom("expected a number between 0 and 24"))
}

fn log_order<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let order = String::deserialize(deserializer)?;
    if valid_log_order(&order).is_none() {
        let known = LOG_ORDERS.join(", ");
        return Err(D::Error::custom(format!("expected one of: {known}")));
    }
    Ok(order)
}

fn archive_months<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u32, D::Error> {
    // Read as a signed number, so that a negative one is out of range and not
    // of the wrong kind.
    let months = i64::deserialize(deserializer)?;
    u32::try_from(months)
        .ok()
        .and_then(valid_archive_months)
        .ok_or_else(|| D::Error::custom("expected a whole number between 1 and 99"))
}

fn log_path<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<PathBuf>, D::Error> {
    path_setting(deserializer, LOG_FILE_KEY)
}

fn archive_folder<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<PathBuf>, D::Error> {
    path_setting(deserializer, "archive-folder")
}

/// The path of the setting `key`, which must not have control characters.
fn path_setting<'de, D: Deserializer<'de>>(
    deserializer: D,
    key: &str,
) -> Result<Option<PathBuf>, D::Error> {
    let path = String::deserialize(deserializer)?;
    if path.chars().any(char::is_control) {
        return Err(D::Error::custom(format!(
            "{key} contains control characters"
        )));
    }
    Ok((!path.is_empty()).then(|| path.into()))
}

/// Why a configured log path cannot be resolved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogPathError {
    NotUnicode,
    ControlCharacters,
    NotAbsolute,
}

impl fmt::Display for LogPathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotUnicode => "log-file is not valid Unicode",
            Self::ControlCharacters => "log-file contains control characters",
            Self::NotAbsolute => "log-file must be absolute or start with a resolvable ~/",
        })
    }
}

impl Error for LogPathError {}

/// Resolve a configured override without depending on the working directory.
pub fn resolve_override(path: &Path, home: &Path) -> Result<Option<PathBuf>, LogPathError> {
    let text = path.to_str().ok_or(LogPathError::NotUnicode)?;
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().any(char::is_control) {
        return Err(LogPathError::ControlCharacters);
    }
    let resolved = if text.starts_with("~/") {
        crate::expand_tilde(path, home)
    } else {
        path.to_owned()
    };
    if !resolved.is_absolute() {
        return Err(LogPathError::NotAbsolute);
    }
    Ok(Some(resolved))
}

/// A time of day as a string `"HH:MM"`.
mod hhmm {
    use super::*;

    pub fn serialize<S: Serializer>(time: &NaiveTime, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format_hhmm(*time))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<NaiveTime, D::Error> {
        // One message for everything, as the one for an unquoted time would
        // not help: TOML reads that as a value of its own kind.
        String::deserialize(deserializer)
            .ok()
            .and_then(|text| parse_hhmm(&text))
            .ok_or_else(|| D::Error::custom("expected a time of day \"HH:MM\" in quotes"))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use chrono::NaiveTime;

    use super::*;

    #[test]
    fn old_autostart_has_no_effect() {
        for value in [true, false] {
            let original = format!("autostart = {value}\n");
            let parsed = Settings::from_toml(&original).unwrap();
            assert_eq!(parsed, Settings::default());
            assert!(!parsed.to_toml().unwrap().contains("autostart"));
        }
    }

    fn hm(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    /// Settings in which every field differs from its default.
    fn all_set() -> Settings {
        Settings {
            hours: 7.5,
            office_hours: 8.75,
            virtual_midnight: hm(3, 30),
            detail_level: DetailLevel::Summary,
            log_order: "task-list".to_string(),
            report_style: ReportStyle::Categorized,
            name: "Zoë \"Z\" O'Brien \\ 時 [x] # =\n\t\u{7f}".to_string(),
            completion: false,
            log_file: Some(PathBuf::from("/home/zoë/time log's/\"timelog\".txt")),
            language: Some("de".to_string()),
            close_to_tray: true,
            archive: true,
            archive_folder: Some(PathBuf::from("/home/zoë/archive \"old\"")),
            archive_months: 12,
        }
    }

    /// The message of the error that `toml` gives.
    fn error(toml: &str) -> String {
        match Settings::from_toml(toml) {
            Ok(settings) => panic!("{toml:?} was accepted: {settings:?}"),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn defaults_follow_gtimelog() {
        assert_eq!(
            Settings::default(),
            Settings {
                hours: 8.0,
                office_hours: 9.0,
                virtual_midnight: hm(2, 0),
                detail_level: DetailLevel::Chronological,
                log_order: "start-time".to_string(),
                report_style: ReportStyle::Plain,
                name: String::new(),
                completion: true,
                log_file: None,
                language: None,
                close_to_tray: false,
                archive: false,
                archive_folder: None,
                archive_months: 2,
            }
        );
    }

    #[test]
    fn empty_file_gives_the_defaults() {
        assert_eq!(Settings::from_toml("").unwrap(), Settings::default());
    }

    #[test]
    fn missing_keys_keep_their_defaults() {
        assert_eq!(
            Settings::from_toml("hours = 7.5\nvirtual-midnight = \"03:30\"").unwrap(),
            Settings {
                hours: 7.5,
                virtual_midnight: hm(3, 30),
                ..Settings::default()
            }
        );
    }

    #[test]
    fn reads_every_key_by_its_kebab_case_name() {
        let toml = r#"
hours = 7.5
office-hours = 8.75
virtual-midnight = "03:30"
detail-level = "grouped"
log-order = "duration"
report-style = "categorized"
name = "Max"
completion = false
log-file = "/tmp/log.txt"
language = "de"
close-to-tray = true
archive = true
archive-folder = "/tmp/archive"
archive-months = 6
"#;
        assert_eq!(
            Settings::from_toml(toml).unwrap(),
            Settings {
                hours: 7.5,
                office_hours: 8.75,
                virtual_midnight: hm(3, 30),
                detail_level: DetailLevel::Grouped,
                log_order: "duration".to_string(),
                report_style: ReportStyle::Categorized,
                name: "Max".to_string(),
                completion: false,
                log_file: Some(PathBuf::from("/tmp/log.txt")),
                language: Some("de".to_string()),
                close_to_tray: true,
                archive: true,
                archive_folder: Some(PathBuf::from("/tmp/archive")),
                archive_months: 6,
            }
        );
    }

    #[test]
    fn hours_accept_integers_and_both_limits() {
        let settings = Settings::from_toml("hours = 0\noffice-hours = 24").unwrap();
        assert_eq!((settings.hours, settings.office_hours), (0.0, 24.0));
    }

    #[test]
    fn rejects_hours_outside_a_day() {
        for key in ["hours", "office-hours"] {
            for value in ["30", "24.01", "-0.5", "-1", "nan", "-nan", "inf", "-inf"] {
                let toml = format!("{key} = {value}");
                let message = error(&toml);
                assert!(message.contains("between 0 and 24"), "{toml}: {message}");
                // The message shows the offending line.
                assert!(message.contains(&toml), "{toml}: {message}");
            }
        }
    }

    #[test]
    fn rejects_bad_virtual_midnight() {
        for value in [
            "\"25:00\"",
            "\"02:60\"",
            "\"2\"",
            "\"\"",
            "\"ää:öö\"",
            "2",
            // Without quotes these are TOML times, not strings.
            "03:30",
            "02:00:00",
        ] {
            let toml = format!("virtual-midnight = {value}");
            let message = error(&toml);
            assert!(message.contains(&toml), "{toml}: {message}");
            assert!(message.contains("\"HH:MM\" in quotes"), "{toml}: {message}");
        }
    }

    #[test]
    fn rejects_unknown_choices() {
        for toml in [
            "detail-level = \"foo\"",
            "detail-level = \"Grouped\"",
            "report-style = \"foo\"",
            "log-order = \"foo\"",
            "log-order = \"\"",
        ] {
            let message = error(toml);
            assert!(message.contains(toml), "{toml}: {message}");
        }
    }

    #[test]
    fn accepts_every_log_order_of_gtimelog() {
        for order in ["start-time", "name", "duration", "task-list"] {
            let settings = Settings::from_toml(&format!("log-order = \"{order}\"")).unwrap();
            assert_eq!(settings.log_order, order);
        }
    }

    #[test]
    fn rejects_wrong_types_and_broken_syntax() {
        for toml in [
            "hours = \"x\"",
            "completion = 1",
            "name = Max",
            "name = \"unterminated",
            "hours = 7\nhours = 8",
            "= 1",
            "\"",
            "[",
            "ä",
        ] {
            error(toml);
        }
    }

    #[test]
    fn deeply_nested_input_is_an_error_not_a_crash() {
        let depth = 100_000;
        for toml in [
            format!("name = {}", "[".repeat(depth)),
            format!("future = {}{}", "[".repeat(depth), "]".repeat(depth)),
            format!("future = {}", "{a=".repeat(depth)),
            format!("{}a = 1", "a.".repeat(depth)),
            format!("[{}a]", "a.".repeat(depth)),
        ] {
            error(&toml);
        }
    }

    #[test]
    fn ignores_unknown_keys_and_tables() {
        for toml in ["future = 1", "[future]\nhours = 30"] {
            assert_eq!(
                Settings::from_toml(toml).unwrap(),
                Settings::default(),
                "{toml}"
            );
        }
    }

    #[test]
    fn misspelled_or_nested_log_keys_require_clarification() {
        for entry in ["log_file = '/data/log'", "[other]\nlog-file = '/data/log'"] {
            for prefix in ["", "hours = '7'\n"] {
                assert!(log_file_issue_field(&format!("{prefix}{entry}")).is_some());
            }
        }
    }

    #[test]
    fn virtual_midnight_accepts_the_first_and_last_minute() {
        for time in ["00:00", "23:59"] {
            assert!(Settings::from_toml(&format!("virtual-midnight = '{time}'")).is_ok());
        }
        assert!(Settings::from_toml("virtual-midnight = '24:00'").is_err());
    }

    #[test]
    fn literal_windows_path_round_trips_without_interpreting_backslashes() {
        let settings = Settings::from_toml(r"log-file = 'C:\Users\test\notes'").unwrap();
        assert_eq!(
            settings.log_file.as_deref(),
            Some(Path::new(r"C:\Users\test\notes"))
        );
        assert_eq!(
            Settings::from_toml(&settings.to_toml().unwrap()).unwrap(),
            settings
        );
    }

    #[test]
    fn escaped_control_characters_in_log_paths_are_invalid() {
        assert!(Settings::from_toml(r#"log-file = "/tmp/a\tb""#).is_err());
    }

    #[test]
    fn archive_settings_default_to_off_two_months_no_folder() {
        let s = Settings::from_toml("").unwrap();
        assert_eq!(
            (s.archive, s.archive_folder, s.archive_months),
            (false, None, DEFAULT_ARCHIVE_MONTHS)
        );
        assert_eq!(DEFAULT_ARCHIVE_MONTHS, 2);
    }

    #[test]
    fn archive_settings_are_read() {
        let s =
            Settings::from_toml("archive = true\narchive-folder = \"~/a\"\narchive-months = 99")
                .unwrap();
        assert_eq!(
            (s.archive, s.archive_folder, s.archive_months),
            (true, Some(PathBuf::from("~/a")), 99)
        );
    }

    #[test]
    fn archive_months_accepts_both_limits() {
        for months in [1, 99] {
            let s = Settings::from_toml(&format!("archive-months = {months}")).unwrap();
            assert_eq!(s.archive_months, months);
        }
    }

    #[test]
    fn rejects_archive_months_outside_1_to_99() {
        for value in ["0", "100", "-1"] {
            let toml = format!("archive-months = {value}");
            let message = error(&toml);
            assert!(message.contains("between 1 and 99"), "{toml}: {message}");
            // The message shows the offending line.
            assert!(message.contains(&toml), "{toml}: {message}");
        }
        for toml in [
            "archive-months = 1.5",
            "archive-months = \"2\"",
            "archive-months = true",
        ] {
            error(toml);
        }
    }

    #[test]
    fn rejects_archive_folder_with_control_characters() {
        let message = error("archive-folder = \"a\\tb\"");
        assert!(
            message.contains("archive-folder contains control characters"),
            "{message}"
        );
    }

    #[test]
    fn archive_settings_round_trip_and_unset_folder_is_not_written() {
        let settings = Settings {
            archive: true,
            archive_months: 12,
            ..Settings::default()
        };
        let toml = settings.to_toml().unwrap();
        assert!(toml.contains("archive = true"), "{toml}");
        assert!(toml.contains("archive-months = 12"), "{toml}");
        assert!(!toml.contains("archive-folder"), "{toml}");
        assert_eq!(Settings::from_toml(&toml).unwrap(), settings);
    }

    #[test]
    fn round_trips_settings_with_every_field_set() {
        let settings = all_set();
        assert_eq!(
            Settings::from_toml(&settings.to_toml().unwrap()).unwrap(),
            settings
        );
    }

    #[test]
    fn round_trips_the_defaults() {
        let settings = Settings::default();
        assert_eq!(
            Settings::from_toml(&settings.to_toml().unwrap()).unwrap(),
            settings
        );
    }

    #[test]
    fn writes_kebab_case_keys_and_hhmm() {
        let toml = Settings {
            name: "Max".to_string(),
            ..all_set()
        }
        .to_toml()
        .unwrap();
        let lines: Vec<&str> = toml.lines().collect();
        for line in [
            "hours = 7.5",
            "office-hours = 8.75",
            "virtual-midnight = \"03:30\"",
            "detail-level = \"summary\"",
            "log-order = \"task-list\"",
            "report-style = \"categorized\"",
            "name = \"Max\"",
            "completion = false",
            "language = \"de\"",
            "close-to-tray = true",
            "archive = true",
            "archive-months = 12",
        ] {
            assert!(lines.contains(&line), "{line} missing in:\n{toml}");
        }
        assert!(lines.iter().any(|line| line.starts_with("log-file = ")));
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("archive-folder = "))
        );
    }

    #[test]
    fn unset_options_are_not_written() {
        let toml = Settings::default().to_toml().unwrap();
        assert!(!toml.contains("log-file"), "{toml}");
        assert!(!toml.contains("language"), "{toml}");
        assert!(!toml.contains("archive-folder"), "{toml}");
    }

    #[test]
    fn to_toml_refuses_values_from_toml_refuses() {
        let cases = [
            (
                "hours",
                Settings {
                    hours: f64::NAN,
                    ..Settings::default()
                },
            ),
            (
                "hours",
                Settings {
                    hours: 25.0,
                    ..Settings::default()
                },
            ),
            (
                "office-hours",
                Settings {
                    office_hours: -1.0,
                    ..Settings::default()
                },
            ),
            (
                "office-hours",
                Settings {
                    office_hours: f64::INFINITY,
                    ..Settings::default()
                },
            ),
            (
                "log-order",
                Settings {
                    log_order: "x".into(),
                    ..Settings::default()
                },
            ),
            (
                "archive-months",
                Settings {
                    archive_months: 0,
                    ..Settings::default()
                },
            ),
            (
                "archive-months",
                Settings {
                    archive_months: 100,
                    ..Settings::default()
                },
            ),
            (
                "log-file",
                Settings {
                    log_file: Some("a\nb".into()),
                    ..Settings::default()
                },
            ),
            (
                "archive-folder",
                Settings {
                    archive_folder: Some("a\tb".into()),
                    ..Settings::default()
                },
            ),
        ];
        for (name, settings) in cases {
            let error = settings.to_toml().expect_err(name).to_string();
            assert!(error.contains(name), "{name}: {error}");
        }
    }

    #[test]
    fn to_toml_writes_the_edges_of_every_range() {
        for hours in [0.0, 24.0] {
            for archive_months in [1, 99] {
                let settings = Settings {
                    hours,
                    office_hours: hours,
                    archive_months,
                    ..Settings::default()
                };
                let written = settings.to_toml().unwrap();
                assert_eq!(
                    Settings::from_toml(&written).unwrap(),
                    settings,
                    "{written}"
                );
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_log_file_path_that_is_not_unicode_is_rejected() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let path = PathBuf::from(OsString::from_vec(b"/tmp/\xff.txt".to_vec()));
        assert!(
            Settings {
                log_file: Some(path),
                ..Settings::default()
            }
            .to_toml()
            .is_err()
        );
    }
}
