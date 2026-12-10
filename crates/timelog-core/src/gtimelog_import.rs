//! Reading the settings of gtimelog, to take them over once.
//!
//! gtimelog 0.12 keeps its settings in GSettings, older versions in the INI
//! file `gtimelogrc`. Nothing here reads either of them: the text of the file
//! or a lookup of GSettings values is passed in. A value that cannot be used
//! counts as absent.

use std::collections::HashMap;
use std::str::Chars;

use chrono::NaiveTime;
use serde::Deserialize;
use serde::de::value::{Error, StrDeserializer};

use crate::settings::{DetailLevel, ReportStyle, Settings, valid_hours, valid_log_order};
use crate::time::parse_hhmm;

/// The GSettings schema of gtimelog.
pub const GSETTINGS_SCHEMA: &str = "org.gtimelog";

/// The section of `gtimelogrc` that holds the settings.
const RC_SECTION: &str = "gtimelog";

/// The name gtimelog uses as long as the user has not entered one.
const NO_NAME: &str = "Anonymous";

/// The settings found in gtimelog; `None` for those that were not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GtimelogValues {
    /// Hours of work to reach per day.
    pub hours: Option<f64>,
    /// Hours to be present per day.
    pub office_hours: Option<f64>,
    /// Time of day at which a new day starts.
    pub virtual_midnight: Option<NaiveTime>,
    /// How much detail the main window shows.
    pub detail_level: Option<DetailLevel>,
    /// Order of tasks and groups.
    pub log_order: Option<String>,
    /// How reports are laid out.
    pub report_style: Option<ReportStyle>,
    /// Name in the heading of reports, empty for none.
    pub name: Option<String>,
    /// Whether the entry field completes what is typed.
    pub completion: Option<bool>,
}

impl GtimelogValues {
    /// Puts the values that are present into `s` and returns their names,
    /// which are those of gtimelog's GSettings keys.
    pub fn apply_to(&self, s: &mut Settings) -> Vec<&'static str> {
        let mut applied = Vec::new();
        let mut take = |key, present: bool| {
            if present {
                applied.push(key);
            }
        };
        take("hours", set(&mut s.hours, &self.hours));
        take("office-hours", set(&mut s.office_hours, &self.office_hours));
        take(
            "virtual-midnight",
            set(&mut s.virtual_midnight, &self.virtual_midnight),
        );
        take("detail-level", set(&mut s.detail_level, &self.detail_level));
        take("log-order", set(&mut s.log_order, &self.log_order));
        take("report-style", set(&mut s.report_style, &self.report_style));
        take("name", set(&mut s.name, &self.name));
        take("gtk-completion", set(&mut s.completion, &self.completion));
        applied
    }
}

/// Reads the contents of a `gtimelogrc` file.
///
/// Keys may be spelled with `-` or `_`.
pub fn parse_gtimelogrc(text: &str) -> GtimelogValues {
    let section = rc_section(text);
    let value = |key: &str| section.get(key).copied();
    let flag = |key: &str| value(key).and_then(parse_rc_bool);
    let hours = |key: &str| value(key).and_then(parse_hours);

    // Two switches of old gtimelog versions make up the detail level.
    let detail_level = match (flag("summary-view"), flag("chronological")) {
        (Some(true), _) => Some(DetailLevel::Summary),
        (_, Some(false)) => Some(DetailLevel::Grouped),
        (None, None) => None,
        // gtimelog is chronological unless told otherwise.
        _ => Some(DetailLevel::Chronological),
    };

    GtimelogValues {
        hours: hours("hours"),
        office_hours: hours("office-hours"),
        virtual_midnight: value("virtual-midnight").and_then(parse_hhmm),
        detail_level,
        // The file has no such setting.
        log_order: None,
        report_style: value("report-style").and_then(parse_choice),
        name: value("name").map(user_name),
        completion: flag("gtk-completion"),
    }
}

/// Reads gtimelog's GSettings. `get` returns the value of a key of
/// [`GSETTINGS_SCHEMA`] as `gsettings get` prints it.
///
/// Returns `None` unless gtimelog has marked its settings as migrated to
/// GSettings. Before that, GSettings holds defaults only and a `gtimelogrc`
/// is what counts.
pub fn parse_gsettings(get: &dyn Fn(&str) -> Option<String>) -> Option<GtimelogValues> {
    let raw = |key: &str| get(key).map(|value| value.trim().to_string());
    if raw("settings-migrated")? != "true" {
        return None;
    }
    let hours = |key: &str| raw(key).and_then(|value| parse_hours(&value));
    let string = |key: &str| raw(key).and_then(|value| parse_gvariant_string(&value));

    Some(GtimelogValues {
        hours: hours("hours"),
        office_hours: hours("office-hours"),
        virtual_midnight: raw("virtual-midnight").and_then(|value| parse_time_pair(&value)),
        detail_level: string("detail-level").and_then(|value| parse_choice(&value)),
        log_order: string("log-order").filter(|value| valid_log_order(value).is_some()),
        report_style: string("report-style").and_then(|value| parse_choice(&value)),
        name: string("name").map(|value| user_name(&value)),
        completion: raw("gtk-completion").and_then(|value| value.parse().ok()),
    })
}

/// Overwrites `target` with `value`, if there is one, and says whether it did.
fn set<T: Clone>(target: &mut T, value: &Option<T>) -> bool {
    if let Some(value) = value {
        target.clone_from(value);
    }
    value.is_some()
}

/// The keys and values of the `[gtimelog]` section of an INI file, read in the
/// style of Python's `RawConfigParser`. Keys are in lower case with `-` for
/// `_`. Lines that make no sense are skipped.
fn rc_section(text: &str) -> HashMap<String, &str> {
    let mut values = HashMap::new();
    let mut in_section = false;
    // An editor may have added a byte order mark.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for line in text.split(['\n', '\r']) {
        let line = line.trim();
        if line.starts_with(['#', ';']) {
            continue;
        }
        let header = line
            .strip_prefix('[')
            .and_then(|rest| rest.rsplit_once(']'));
        if let Some((name, _)) = header {
            in_section = name == RC_SECTION;
        } else if in_section && let Some((key, value)) = line.split_once(['=', ':']) {
            let key = key.trim_end().to_lowercase().replace('_', "-");
            values.insert(key, value.trim_start());
        }
    }
    values
}

/// A truth value as `RawConfigParser` reads it.
fn parse_rc_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "1" | "yes" | "true" | "on" => Some(true),
        "0" | "no" | "false" | "off" => Some(false),
        _ => None,
    }
}

fn parse_hours(value: &str) -> Option<f64> {
    value.parse().ok().and_then(valid_hours)
}

/// One of the names an enum has in the settings file.
fn parse_choice<'a, T: Deserialize<'a>>(name: &'a str) -> Option<T> {
    T::deserialize(StrDeserializer::<Error>::new(name)).ok()
}

fn user_name(name: &str) -> String {
    if name == NO_NAME {
        String::new()
    } else {
        name.to_string()
    }
}

/// A pair `(hour, minute)`.
fn parse_time_pair(value: &str) -> Option<NaiveTime> {
    let (hour, minute) = value
        .strip_prefix('(')?
        .strip_suffix(')')?
        .split_once(',')?;
    NaiveTime::from_hms_opt(hour.trim().parse().ok()?, minute.trim().parse().ok()?, 0)
}

/// A string in the text format of GVariant: between `'` or `"`, with
/// backslash escapes.
fn parse_gvariant_string(value: &str) -> Option<String> {
    let mut chars = value.chars();
    let quote = chars.next().filter(|c| matches!(c, '\'' | '"'))?;
    let mut string = String::new();
    loop {
        match chars.next()? {
            '\\' => string.push(unescape(&mut chars)?),
            c if c == quote => break,
            c => string.push(c),
        }
    }
    // The closing quote ends the value.
    chars.next().is_none().then_some(string)
}

/// The character an escape sequence stands for, read after its backslash.
fn unescape(chars: &mut Chars) -> Option<char> {
    Some(match chars.next()? {
        'a' => '\u{7}',
        'b' => '\u{8}',
        'f' => '\u{c}',
        'n' => '\n',
        'r' => '\r',
        't' => '\t',
        'v' => '\u{b}',
        'u' => code_point(chars, 4)?,
        'U' => code_point(chars, 8)?,
        other => other,
    })
}

/// The character given by the next `digits` hexadecimal digits, at most 8.
fn code_point(chars: &mut Chars, digits: u32) -> Option<char> {
    let mut code = 0;
    for _ in 0..digits {
        code = code * 16 + chars.next()?.to_digit(16)?;
    }
    char::from_u32(code)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use chrono::NaiveTime;

    use super::*;
    use crate::settings::{DetailLevel, ReportStyle, Settings};

    fn hm(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    /// Parses a `[gtimelog]` section with these lines.
    fn rc(lines: &str) -> GtimelogValues {
        parse_gtimelogrc(&format!("[gtimelog]\n{lines}\n"))
    }

    /// Parses migrated GSettings with these keys and raw values.
    fn gsettings(values: &[(&str, &str)]) -> GtimelogValues {
        let mut map = HashMap::from([("settings-migrated", "true")]);
        map.extend(values.iter().copied());
        parse_gsettings(&|k| map.get(k).map(|s| s.to_string())).unwrap()
    }

    #[test]
    fn reads_legacy_rc() {
        let v = parse_gtimelogrc(
            "[gtimelog]\nHours = 7.5\noffice-hours: 8.5\nvirtual_midnight = 03:00\nreport_style = categorized\nname = Max\nchronological = False\nsummary_view = no\ngtk-completion = off\n",
        );
        assert_eq!(v.hours, Some(7.5));
        assert_eq!(v.office_hours, Some(8.5));
        assert_eq!(v.virtual_midnight, Some(hm(3, 0)));
        assert_eq!(v.report_style, Some(ReportStyle::Categorized));
        assert_eq!(v.name.as_deref(), Some("Max"));
        assert_eq!(v.detail_level, Some(DetailLevel::Grouped));
        assert_eq!(v.completion, Some(false));
        // The old file knows no log order.
        assert_eq!(v.log_order, None);
    }

    #[test]
    fn rc_edge_cases() {
        assert_eq!(
            parse_gtimelogrc("[gtimelog]\nname = Anonymous\n")
                .name
                .as_deref(),
            Some("")
        );
        assert_eq!(
            parse_gtimelogrc("[gtimelog]\nsummary_view = 1\n").detail_level,
            Some(DetailLevel::Summary)
        );
        assert_eq!(parse_gtimelogrc("[gtimelog]\nhours = abc\n").hours, None);
        assert_eq!(parse_gtimelogrc("[other]\nhours = 7\n").hours, None);
        assert_eq!(
            parse_gtimelogrc("# c\n; c\n[gtimelog]\nhours=6\n").hours,
            Some(6.0)
        );
    }

    #[test]
    fn rc_without_known_values_gives_nothing() {
        for text in [
            "",
            "[gtimelog]\n",
            "hours = 7\n",
            "[GTimeLog]\nhours = 7\n",
            "[gtimelog]\nlist-email = a@example.com\neditor = vi\n",
        ] {
            assert_eq!(
                parse_gtimelogrc(text),
                GtimelogValues::default(),
                "{text:?}"
            );
        }
    }

    #[test]
    fn rc_reads_only_the_gtimelog_section() {
        let v = parse_gtimelogrc(
            "[a]\nhours = 1\n[gtimelog]\nhours = 2\n[b]\nhours = 3\noffice-hours = 4\n",
        );
        assert_eq!((v.hours, v.office_hours), (Some(2.0), None));
    }

    #[test]
    fn rc_comment_lines_do_not_count() {
        let v = rc("hours = 6\n# hours = 1\n  ; hours = 2\n#[other]\n; [other]\noffice-hours = 7");
        assert_eq!((v.hours, v.office_hours), (Some(6.0), Some(7.0)));
    }

    #[test]
    fn rc_splits_at_the_first_delimiter() {
        assert_eq!(rc("name = a: b").name.as_deref(), Some("a: b"));
        assert_eq!(rc("name: a = b").name.as_deref(), Some("a = b"));
        assert_eq!(
            rc("virtual-midnight: 03:30").virtual_midnight,
            Some(hm(3, 30))
        );
        assert_eq!(
            rc("virtual-midnight=03:30").virtual_midnight,
            Some(hm(3, 30))
        );
    }

    #[test]
    fn rc_normalises_keys_but_not_values() {
        let v = rc("  OFFICE_HOURS  =  6  \r\n\tGtk_Completion:YES\nNAME = My_Name # 1");
        assert_eq!(v.office_hours, Some(6.0));
        assert_eq!(v.completion, Some(true));
        // There are no comments after a value.
        assert_eq!(v.name.as_deref(), Some("My_Name # 1"));
    }

    #[test]
    fn rc_has_no_continuation_lines() {
        // Both cases differ from Python's `RawConfigParser` on purpose: the import is tolerant
        // (owner's decision of 2026-12-10).
        // The indented line has no delimiter and is skipped; Python would join it to the value.
        assert_eq!(rc("name = Max\n  Mustermann").name.as_deref(), Some("Max"));
        // The indented line is read as a setting of its own; Python would make it part of the name.
        let v = rc("name = Max\n  hours = 9");
        assert_eq!(v.hours, Some(9.0));
        assert_eq!(v.name.as_deref(), Some("Max"));
    }

    #[test]
    fn rc_accepts_every_line_ending_and_a_byte_order_mark() {
        for end in ["\n", "\r\n", "\r"] {
            let text = format!("\u{feff}[gtimelog]{end}hours = 6{end}name = Max{end}");
            let v = parse_gtimelogrc(&text);
            assert_eq!(
                (v.hours, v.name.as_deref()),
                (Some(6.0), Some("Max")),
                "{end:?}"
            );
        }
    }

    #[test]
    fn rc_booleans() {
        for (value, expected) in [
            ("1", Some(true)),
            ("yes", Some(true)),
            ("True", Some(true)),
            ("ON", Some(true)),
            ("0", Some(false)),
            ("No", Some(false)),
            ("FALSE", Some(false)),
            ("off", Some(false)),
            ("2", None),
            ("", None),
            ("'true'", None),
            ("ja", None),
        ] {
            assert_eq!(
                rc(&format!("gtk-completion = {value}")).completion,
                expected,
                "{value:?}"
            );
        }
    }

    #[test]
    fn rc_detail_level_combines_two_keys() {
        use DetailLevel::{Chronological, Grouped, Summary};
        for (lines, expected) in [
            ("", None),
            ("chronological = maybe\nsummary_view = maybe", None),
            ("chronological = True", Some(Chronological)),
            ("chronological = False", Some(Grouped)),
            ("summary_view = True", Some(Summary)),
            // gtimelog is chronological unless told otherwise.
            ("summary_view = False", Some(Chronological)),
            ("chronological = True\nsummary_view = True", Some(Summary)),
            ("chronological = False\nsummary-view = True", Some(Summary)),
            (
                "chronological = True\nsummary_view = False",
                Some(Chronological),
            ),
            ("chronological = False\nsummary_view = False", Some(Grouped)),
        ] {
            assert_eq!(rc(lines).detail_level, expected, "{lines:?}");
        }
    }

    #[test]
    fn rc_drops_hours_outside_a_day() {
        for value in [
            "-0.5", "24.5", "30", "nan", "-nan", "NaN", "inf", "-inf", "infinity", "1e400", "",
        ] {
            let v = rc(&format!("hours = {value}\noffice-hours = {value}"));
            assert_eq!((v.hours, v.office_hours), (None, None), "{value:?}");
        }
        let v = rc("hours = 0\noffice-hours = 24");
        assert_eq!((v.hours, v.office_hours), (Some(0.0), Some(24.0)));
    }

    #[test]
    fn rc_drops_unusable_values() {
        for line in [
            "virtual-midnight = 25:00",
            "virtual-midnight = (2, 0)",
            "virtual-midnight = ",
            "report-style = fancy",
            "report-style = 'plain'",
        ] {
            assert_eq!(rc(line), GtimelogValues::default(), "{line:?}");
        }
    }

    #[test]
    fn gsettings_only_counts_after_migration() {
        let map = HashMap::from([("settings-migrated", "false")]);
        assert!(parse_gsettings(&|k| map.get(k).map(|s| s.to_string())).is_none());
    }

    #[test]
    fn gsettings_needs_a_clear_migration_flag() {
        for flag in [None, Some(""), Some("1"), Some("'true'"), Some("True")] {
            let get = |key: &str| match key {
                "settings-migrated" => flag.map(String::from),
                "hours" => Some("7.0".to_string()),
                _ => None,
            };
            assert_eq!(parse_gsettings(&get), None, "{flag:?}");
        }
    }

    #[test]
    fn reads_gsettings_values() {
        let map = HashMap::from([
            ("settings-migrated", "true"),
            ("hours", "8.0"),
            ("office-hours", "9.5"),
            ("virtual-midnight", "(3, 30)"),
            ("detail-level", "'grouped'"),
            ("log-order", "'start-time'"),
            ("report-style", "'plain'"),
            ("name", "'Max'"),
            ("gtk-completion", "false"),
        ]);
        let v = parse_gsettings(&|k| map.get(k).map(|s| s.to_string())).unwrap();
        assert_eq!(
            (v.hours, v.office_hours, v.virtual_midnight),
            (Some(8.0), Some(9.5), Some(hm(3, 30)))
        );
        assert_eq!(
            (v.detail_level, v.completion),
            (Some(DetailLevel::Grouped), Some(false))
        );
        assert_eq!(v.log_order.as_deref(), Some("start-time"));
        assert_eq!(v.report_style, Some(ReportStyle::Plain));
        assert_eq!(v.name.as_deref(), Some("Max"));
    }

    #[test]
    fn gsettings_asks_only_for_keys_of_the_schema() {
        let asked = RefCell::new(Vec::new());
        parse_gsettings(&|key| {
            asked.borrow_mut().push(key.to_string());
            (key == "settings-migrated").then(|| "true".to_string())
        });
        let mut asked = asked.into_inner();
        asked.sort();
        assert_eq!(
            asked,
            [
                "detail-level",
                "gtk-completion",
                "hours",
                "log-order",
                "name",
                "office-hours",
                "report-style",
                "settings-migrated",
                "virtual-midnight",
            ]
        );
        assert_eq!(GSETTINGS_SCHEMA, "org.gtimelog");
    }

    #[test]
    fn gsettings_without_values_gives_nothing() {
        assert_eq!(gsettings(&[]), GtimelogValues::default());
    }

    #[test]
    fn gsettings_ignores_surrounding_whitespace() {
        // The output of `gsettings get` ends with a line break.
        let v = gsettings(&[
            ("settings-migrated", "true\n"),
            ("hours", "7.5\n"),
            ("virtual-midnight", "(3, 30)\n"),
            ("name", "'Max'\n"),
            ("gtk-completion", "true\r\n"),
        ]);
        assert_eq!(v.hours, Some(7.5));
        assert_eq!(v.virtual_midnight, Some(hm(3, 30)));
        assert_eq!(v.name.as_deref(), Some("Max"));
        assert_eq!(v.completion, Some(true));
    }

    #[test]
    fn gsettings_numbers() {
        for (raw, expected) in [
            ("8", Some(8.0)),
            ("8.0", Some(8.0)),
            ("0", Some(0.0)),
            ("24.0", Some(24.0)),
            ("7.7000000000000002", Some(7.7)),
            ("24.5", None),
            ("-1.0", None),
            ("nan", None),
            ("inf", None),
            ("-inf", None),
            ("'8'", None),
            ("", None),
        ] {
            let v = gsettings(&[("hours", raw), ("office-hours", raw)]);
            assert_eq!((v.hours, v.office_hours), (expected, expected), "{raw:?}");
        }
    }

    #[test]
    fn gsettings_time_pairs() {
        for (raw, expected) in [
            ("(2, 0)", Some(hm(2, 0))),
            ("(23, 59)", Some(hm(23, 59))),
            ("(3,30)", Some(hm(3, 30))),
            ("(24, 0)", None),
            ("(2, 60)", None),
            ("(-1, 0)", None),
            ("(2, 0, 0)", None),
            ("(2)", None),
            ("(,)", None),
            ("()", None),
            ("(", None),
            (")", None),
            ("2, 0", None),
            ("(2, 0", None),
            ("'02:00'", None),
            ("(ä, ö)", None),
            ("(99999999999, 0)", None),
        ] {
            assert_eq!(
                gsettings(&[("virtual-midnight", raw)]).virtual_midnight,
                expected,
                "{raw:?}"
            );
        }
    }

    #[test]
    fn gsettings_strings_are_unquoted_and_unescaped() {
        for (raw, expected) in [
            ("''", ""),
            ("'Max Muster'", "Max Muster"),
            ("\"O'Brien\"", "O'Brien"),
            (r#"'say "hi"'"#, r#"say "hi""#),
            (r#""O'Brien \"Bo\"""#, r#"O'Brien "Bo""#),
            (r"'it\'s'", "it's"),
            (r"'a\\b'", r"a\b"),
            (r"'a\\n'", r"a\n"),
            (r"'\a\b\f\n\r\t\v'", "\u{7}\u{8}\u{c}\n\r\t\u{b}"),
            (r"'a\u200db'", "a\u{200d}b"),
            (r"'\U000e0001!'", "\u{e0001}!"),
            ("'Zoë 時 🕑'", "Zoë 時 🕑"),
            (r"'\ä'", "ä"),
            ("'Anonymous'", ""),
            ("'anonymous'", "anonymous"),
        ] {
            assert_eq!(
                gsettings(&[("name", raw)]).name.as_deref(),
                Some(expected),
                "{raw}"
            );
        }
    }

    #[test]
    fn gsettings_drops_malformed_strings() {
        for raw in [
            "",
            "Max",
            "'",
            "\"",
            "'Max",
            "Max'",
            "'Max\"",
            "'a'b'",
            "'a' 'b'",
            "'Max\\'",
            "'\\",
            r"'\u'",
            r"'\u12'",
            r"'\u12",
            r"'\uzzzz'",
            r"'\u+041'",
            r"'\ud800'",
            r"'\U00110000'",
            r"'\Uffffffff'",
            r"'\uää'",
            "ä",
            "ä'",
        ] {
            assert_eq!(gsettings(&[("name", raw)]).name, None, "{raw:?}");
        }
    }

    #[test]
    fn gsettings_choices() {
        for (raw, expected) in [
            ("'chronological'", Some(DetailLevel::Chronological)),
            ("'grouped'", Some(DetailLevel::Grouped)),
            ("'summary'", Some(DetailLevel::Summary)),
            ("'foo'", None),
            ("grouped", None),
        ] {
            let v = gsettings(&[("detail-level", raw)]);
            assert_eq!(v.detail_level, expected, "{raw:?}");
        }
        for (raw, expected) in [
            ("'plain'", Some(ReportStyle::Plain)),
            ("'categorized'", Some(ReportStyle::Categorized)),
            ("'foo'", None),
        ] {
            let v = gsettings(&[("report-style", raw)]);
            assert_eq!(v.report_style, expected, "{raw:?}");
        }
        for (raw, expected) in [
            ("'start-time'", Some("start-time")),
            ("'name'", Some("name")),
            ("'duration'", Some("duration")),
            ("'task-list'", Some("task-list")),
            ("'foo'", None),
            ("name", None),
        ] {
            let v = gsettings(&[("log-order", raw)]);
            assert_eq!(v.log_order.as_deref(), expected, "{raw:?}");
        }
    }

    #[test]
    fn gsettings_booleans_are_true_or_false() {
        for (raw, expected) in [
            ("true", Some(true)),
            ("false", Some(false)),
            ("1", None),
            ("yes", None),
            ("False", None),
        ] {
            let v = gsettings(&[("gtk-completion", raw)]);
            assert_eq!(v.completion, expected, "{raw:?}");
        }
    }

    #[test]
    fn apply_reports_applied_keys() {
        let mut s = Settings::default();
        let v = GtimelogValues {
            hours: Some(7.0),
            ..Default::default()
        };
        assert_eq!(v.apply_to(&mut s), vec!["hours"]);
        assert_eq!(s.hours, 7.0);
    }

    #[test]
    fn apply_takes_over_every_value_and_nothing_else() {
        let values = GtimelogValues {
            hours: Some(7.0),
            office_hours: Some(8.0),
            virtual_midnight: Some(hm(4, 0)),
            detail_level: Some(DetailLevel::Summary),
            log_order: Some("name".to_string()),
            report_style: Some(ReportStyle::Categorized),
            name: Some("Max".to_string()),
            completion: Some(false),
        };
        // Settings of rs-timelog alone are not touched.
        let own = Settings {
            log_file: Some("/tmp/log.txt".into()),
            language: Some("de".to_string()),
            autostart: true,
            close_to_tray: true,
            ..Settings::default()
        };
        let mut settings = own.clone();
        assert_eq!(
            values.apply_to(&mut settings),
            [
                "hours",
                "office-hours",
                "virtual-midnight",
                "detail-level",
                "log-order",
                "report-style",
                "name",
                "gtk-completion",
            ]
        );
        assert_eq!(
            settings,
            Settings {
                hours: 7.0,
                office_hours: 8.0,
                virtual_midnight: hm(4, 0),
                detail_level: DetailLevel::Summary,
                log_order: "name".to_string(),
                report_style: ReportStyle::Categorized,
                name: "Max".to_string(),
                completion: false,
                ..own
            }
        );
    }

    #[test]
    fn apply_without_values_changes_nothing() {
        let before = Settings {
            hours: 6.0,
            name: "Max".to_string(),
            ..Settings::default()
        };
        let mut settings = before.clone();
        assert!(GtimelogValues::default().apply_to(&mut settings).is_empty());
        assert_eq!(settings, before);
    }

    #[test]
    fn hostile_input_does_not_panic() {
        let inputs = [
            "",
            "\0",
            "[",
            "]",
            "[]",
            "[]]",
            "][",
            "[gtimelog",
            "gtimelog]",
            "[ä]",
            "=",
            ":",
            "[gtimelog]\n=",
            "[gtimelog]\n:\n= x",
            "[gtimelog]\nhours",
            "[gtimelog]\nhours =",
            "[gtimelog]\nname = '",
            "[gtimelog]\nname = \"",
            "[gtimelog]\nİ_Ü = ǅ",
            "'",
            "\"",
            "\\",
            "'\\",
            "'\\u",
            "'\\U0000",
            "'ä\\uä'",
            "(",
            "(,",
            "(1,",
            ",)",
            "(ä)",
            "ä(",
            "🕑",
            "nan",
            "inf",
        ];
        for input in inputs {
            parse_gtimelogrc(input);
            parse_gtimelogrc(&format!("[gtimelog]\nvirtual-midnight = {input}"));
            parse_gsettings(&|key| {
                Some(if key == "settings-migrated" {
                    "true".to_string()
                } else {
                    input.to_string()
                })
            });
        }
    }
}
