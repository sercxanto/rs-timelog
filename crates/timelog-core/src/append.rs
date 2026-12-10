//! Computing what to append to a log file for a new entry.

use std::error::Error;
use std::fmt;

use chrono::{NaiveDateTime, NaiveTime, Timelike};

use crate::correction::apply_correction;
use crate::parse::{LineEnding, ParsedLog};
use crate::time::{format_timestamp, virtual_day};

/// Why a text cannot become an entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppendError {
    /// There is nothing but whitespace.
    EmptyText,
    /// The text does not fit on one line.
    ContainsLineBreak,
}

impl fmt::Display for AppendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::EmptyText => "the entry text is empty",
            Self::ContainsLineBreak => "the entry text contains a line break",
        })
    }
}

impl Error for AppendError {}

/// The line terminator of the system, for log files that do not have one yet.
pub fn platform_line_ending() -> LineEnding {
    if cfg!(windows) {
        LineEnding::CrLf
    } else {
        LineEnding::Lf
    }
}

/// Computes what to append to a log file to add an entry ending `now`.
///
/// `log` must be the parsed current contents of the file, and the result is
/// meant to be written to its end as it is. It consists of a terminator for an
/// unterminated last line, a blank line if the latest entry belongs to another
/// virtual day, and the line of the new entry. Terminators follow the style of
/// the file, or `default_ending` if it has none.
///
/// `text` is trimmed and the seconds of `now` are dropped. A time correction
/// at the start of the text (`10:30 Text`, `-15 Text`, `+N Text`, see
/// [`apply_correction`]) sets the time of the entry and is not part of its
/// text; the blank line depends on the corrected time.
pub fn append_text(
    log: &ParsedLog,
    now: NaiveDateTime,
    text: &str,
    vm: NaiveTime,
    default_ending: LineEnding,
) -> Result<String, AppendError> {
    // Line breaks at either end are trimmed away, only inner ones are an error.
    let text = text.trim();
    if text.contains(['\n', '\r']) {
        return Err(AppendError::ContainsLineBreak);
    }
    if text.is_empty() {
        return Err(AppendError::EmptyText);
    }
    let now = now
        .with_second(0)
        .and_then(|t| t.with_nanosecond(0))
        .expect("zero is a valid second and nanosecond");
    let ending = log.line_ending.unwrap_or(default_ending).as_str();

    let mut appended = String::new();
    if log.needs_newline_before_append {
        appended.push_str(ending);
    }
    let corrected = apply_correction(log, text, now, vm);
    let day = virtual_day(corrected.timestamp, vm);
    if log
        .last_entry()
        .is_some_and(|last| virtual_day(last.timestamp, vm) != day)
    {
        appended.push_str(ending);
    }
    let timestamp = format_timestamp(corrected.timestamp);
    let text = corrected.text;
    appended.push_str(&format!("{timestamp}: {text}{ending}"));
    Ok(appended)
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, Timelike};

    use super::*;
    use crate::parse::parse_log as p;
    use crate::time::DEFAULT_VIRTUAL_MIDNIGHT;

    const VM: NaiveTime = DEFAULT_VIRTUAL_MIDNIGHT; // 02:00

    fn dt(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(year, month, day)
            .unwrap()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
    }

    /// Appends `text` to `file` on the 26th at 09:00 with LF as the default.
    fn at_nine(file: &[u8], text: &str) -> Result<String, AppendError> {
        append_text(&p(file), dt(2026, 11, 26, 9, 0), text, VM, LineEnding::Lf)
    }

    #[test]
    fn first_line_in_empty_file_truncates_seconds() {
        let now = dt(2026, 11, 26, 8, 30).with_second(45).unwrap();
        assert_eq!(
            append_text(&p(b""), now, "arrived", VM, LineEnding::Lf).unwrap(),
            "2026-11-26 08:30: arrived\n"
        );
    }

    #[test]
    fn same_virtual_day_has_no_blank_line() {
        assert_eq!(
            append_text(
                &p(b"2026-11-26 08:30: arrived\n"),
                dt(2026, 11, 26, 9, 15),
                "Review",
                VM,
                LineEnding::Lf
            )
            .unwrap(),
            "2026-11-26 09:15: Review\n"
        );
    }

    #[test]
    fn new_virtual_day_gets_blank_line() {
        assert_eq!(
            append_text(
                &p(b"2026-11-25 17:00: a\n"),
                dt(2026, 11, 26, 8, 30),
                "arrived",
                VM,
                LineEnding::Lf
            )
            .unwrap(),
            "\n2026-11-26 08:30: arrived\n"
        );
        let late = p(b"2026-11-26 01:30: late\n");
        assert_eq!(
            append_text(&late, dt(2026, 11, 26, 1, 50), "x", VM, LineEnding::Lf).unwrap(),
            "2026-11-26 01:50: x\n"
        );
        assert_eq!(
            append_text(&late, dt(2026, 11, 26, 2, 0), "x", VM, LineEnding::Lf).unwrap(),
            "\n2026-11-26 02:00: x\n"
        );
    }

    #[test]
    fn adds_missing_final_newline_first() {
        assert_eq!(
            at_nine(b"2026-11-26 08:30: a", "b").unwrap(),
            "\n2026-11-26 09:00: b\n"
        );
        assert_eq!(
            append_text(
                &p(b"2026-11-25 17:00: a"),
                dt(2026, 11, 26, 8, 0),
                "b",
                VM,
                LineEnding::Lf
            )
            .unwrap(),
            "\n\n2026-11-26 08:00: b\n"
        );
    }

    #[test]
    fn keeps_existing_line_ending_else_uses_default() {
        assert_eq!(
            at_nine(b"2026-11-26 08:30: a\r\n", "b").unwrap(),
            "2026-11-26 09:00: b\r\n"
        );
        assert_eq!(
            append_text(&p(b""), dt(2026, 11, 26, 9, 0), "b", VM, LineEnding::CrLf).unwrap(),
            "2026-11-26 09:00: b\r\n"
        );
        // An LF file stays LF even where the system would use CRLF.
        assert_eq!(
            append_text(
                &p(b"2026-11-26 08:30: a\n"),
                dt(2026, 11, 26, 9, 0),
                "b",
                VM,
                LineEnding::CrLf
            )
            .unwrap(),
            "2026-11-26 09:00: b\n"
        );
    }

    #[test]
    fn existing_line_ending_applies_to_every_added_terminator() {
        // Missing final newline and a new day: three CRLF terminators.
        assert_eq!(
            at_nine(b"# log\r\n2026-11-25 17:00: a", "b").unwrap(),
            "\r\n\r\n2026-11-26 09:00: b\r\n"
        );
    }

    #[test]
    fn blank_line_decision_uses_latest_entry_not_last_line() {
        assert_eq!(
            append_text(
                &p(b"2026-11-26 09:00: x\n2026-11-25 17:00: y\n"),
                dt(2026, 11, 26, 10, 0),
                "z",
                VM,
                LineEnding::Lf
            )
            .unwrap(),
            "2026-11-26 10:00: z\n"
        );
    }

    #[test]
    fn comment_only_file_gets_no_blank_line() {
        assert_eq!(at_nine(b"# notes\n", "x").unwrap(), "2026-11-26 09:00: x\n");
    }

    #[test]
    fn appends_the_corrected_entry() {
        assert_eq!(
            at_nine(b"2026-11-26 08:30: arrived\n", "08:45 Review").unwrap(),
            "2026-11-26 08:45: Review\n"
        );
    }

    #[test]
    fn correction_decides_the_blank_line() {
        assert_eq!(
            append_text(
                &p(b"2026-11-25 17:00: a\n"),
                dt(2026, 11, 26, 9, 0),
                "08:30 arrived",
                VM,
                LineEnding::Lf
            )
            .unwrap(),
            "\n2026-11-26 08:30: arrived\n"
        );
        // 01:50 on the 26th still belongs to the 25th, and so does 01:55.
        assert_eq!(
            append_text(
                &p(b"2026-11-26 01:50: late\n"),
                dt(2026, 11, 26, 2, 5),
                "-10 x",
                VM,
                LineEnding::Lf
            )
            .unwrap(),
            "2026-11-26 01:55: x\n"
        );
    }

    #[test]
    fn invalid_correction_is_entered_as_typed() {
        assert_eq!(
            at_nine(b"", "25:00 Mail").unwrap(),
            "2026-11-26 09:00: 25:00 Mail\n"
        );
    }

    #[test]
    fn trims_text() {
        assert_eq!(
            at_nine(b"", "  Mail  ").unwrap(),
            "2026-11-26 09:00: Mail\n"
        );
    }

    #[test]
    fn allows_line_breaks_that_trimming_removes() {
        assert_eq!(
            at_nine(b"", "\r\n Mail\r\n").unwrap(),
            "2026-11-26 09:00: Mail\n"
        );
    }

    #[test]
    fn rejects_empty_text() {
        for t in ["", "   ", " \r\n "] {
            assert_eq!(at_nine(b"", t), Err(AppendError::EmptyText), "{t:?}");
        }
    }

    #[test]
    fn rejects_line_breaks() {
        for t in ["a\nb", "a\rb", "a\r\nb", " a\nb \n"] {
            assert_eq!(
                at_nine(b"", t),
                Err(AppendError::ContainsLineBreak),
                "{t:?}"
            );
        }
    }

    #[test]
    fn errors_describe_themselves() {
        let error: &dyn std::error::Error = &AppendError::EmptyText;
        assert_eq!(error.to_string(), "the entry text is empty");
        assert_eq!(
            AppendError::ContainsLineBreak.to_string(),
            "the entry text contains a line break"
        );
    }

    #[test]
    fn appended_file_parses_as_before_plus_the_new_entry() {
        let files: [&[u8]; 10] = [
            b"",
            b"# notes",
            b"\xEF\xBB\xBF",
            b"\xEF\xBB\xBF2026-11-26 08:30: a",
            b"2026-11-26 08:30: a\n\n",
            b"2026-11-25 17:00: a\r\n2026-11-26 08:30: b",
            b"2026-11-26 08:30: a\r",
            b"2026-11-25 17:00: a\r",
            b"2026-11-26 08:30: a\r\n2026-11-26 08:40: b\r",
            b"2026-11-26 08:30: caf\xE9",
        ];
        for file in files {
            for default_ending in [LineEnding::Lf, LineEnding::CrLf] {
                let before = p(file);
                let added = append_text(
                    &before,
                    dt(2026, 11, 26, 9, 0),
                    "# Projekt: x -- y",
                    VM,
                    default_ending,
                )
                .unwrap();
                let after = p(&[file, added.as_bytes()].concat());

                let (new, old) = after.entries.split_last().unwrap();
                assert_eq!(old, before.entries, "{file:?}");
                assert_eq!(
                    (new.timestamp, new.text.as_str()),
                    (dt(2026, 11, 26, 9, 0), "# Projekt: x -- y"),
                    "{file:?}"
                );
                assert_eq!(after.diagnostics, before.diagnostics, "{file:?}");
                assert!(!after.needs_newline_before_append, "{file:?}");
            }
        }
    }

    #[test]
    fn lone_cr_before_a_new_day_leaves_no_blank_line() {
        // The final `\r` and the added `\n` form one CRLF, so the cosmetic blank line before
        // the new day is missing. This is accepted: such files are rare (OP-021).
        assert_eq!(
            at_nine(b"2026-11-25 17:00: a\r", "b").unwrap(),
            "\n2026-11-26 09:00: b\n"
        );
    }

    #[cfg(windows)]
    #[test]
    fn platform_line_ending_is_crlf_on_windows() {
        assert_eq!(platform_line_ending(), LineEnding::CrLf);
    }

    #[cfg(not(windows))]
    #[test]
    fn platform_line_ending_is_lf_elsewhere() {
        assert_eq!(platform_line_ending(), LineEnding::Lf);
    }
}
