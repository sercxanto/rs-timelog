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
    #[serde(serialize_with = "lossy_path")]
    pub log_file: Option<PathBuf>,
    /// Language of the user interface, if not that of the system.
    pub language: Option<String>,
    /// Whether to start when the user logs in.
    pub autostart: bool,
    /// Whether closing the window leaves the program running in the tray.
    pub close_to_tray: bool,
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
            autostart: false,
            close_to_tray: false,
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
    /// TOML holds Unicode only: parts of a `log_file` path that are not
    /// Unicode are replaced by U+FFFD.
    pub fn to_toml(&self) -> String {
        toml::to_string(self).expect("every setting can be written as TOML")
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

/// `hours`, if it is a possible number of hours per day.
pub(crate) fn valid_hours(hours: f64) -> Option<f64> {
    // NaN is in no range.
    HOURS_RANGE.contains(&hours).then_some(hours)
}

/// `order`, if it is a known order of the log view.
pub(crate) fn valid_log_order(order: &str) -> Option<&str> {
    LOG_ORDERS.contains(&order).then_some(order)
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

/// Writes a path as text. Serde's own way fails for paths that are not Unicode.
fn lossy_path<S: Serializer>(path: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error> {
    path.as_deref()
        .map(Path::to_string_lossy)
        .serialize(serializer)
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
            autostart: true,
            close_to_tray: true,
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
                autostart: false,
                close_to_tray: false,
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
autostart = true
close-to-tray = true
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
                autostart: true,
                close_to_tray: true,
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
    fn round_trips_settings_with_every_field_set() {
        let settings = all_set();
        assert_eq!(Settings::from_toml(&settings.to_toml()).unwrap(), settings);
    }

    #[test]
    fn round_trips_the_defaults() {
        let settings = Settings::default();
        assert_eq!(Settings::from_toml(&settings.to_toml()).unwrap(), settings);
    }

    #[test]
    fn writes_kebab_case_keys_and_hhmm() {
        let toml = Settings {
            name: "Max".to_string(),
            ..all_set()
        }
        .to_toml();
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
            "autostart = true",
            "close-to-tray = true",
        ] {
            assert!(lines.contains(&line), "{line} missing in:\n{toml}");
        }
        assert!(lines.iter().any(|line| line.starts_with("log-file = ")));
    }

    #[test]
    fn unset_options_are_not_written() {
        let toml = Settings::default().to_toml();
        assert!(!toml.contains("log-file"), "{toml}");
        assert!(!toml.contains("language"), "{toml}");
    }

    #[test]
    fn writing_non_finite_hours_does_not_panic() {
        // Only reachable by setting the field directly, reading rejects it.
        let toml = Settings {
            hours: f64::NAN,
            office_hours: f64::INFINITY,
            ..Settings::default()
        }
        .to_toml();
        assert!(toml.contains("hours = nan"), "{toml}");
        assert!(toml.contains("office-hours = inf"), "{toml}");
    }

    #[cfg(unix)]
    #[test]
    fn a_log_file_path_that_is_not_unicode_is_written_lossily() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let path = PathBuf::from(OsString::from_vec(b"/tmp/\xff.txt".to_vec()));
        let toml = Settings {
            log_file: Some(path),
            ..Settings::default()
        }
        .to_toml();
        assert_eq!(
            Settings::from_toml(&toml).unwrap().log_file,
            Some(PathBuf::from("/tmp/\u{fffd}.txt"))
        );
    }
}
