//! Reading a log file: entries plus diagnostics for everything suspicious.

use std::borrow::Cow;

use chrono::NaiveDateTime;

use crate::entry::Entry;
use crate::time::parse_timestamp;

/// The UTF-8 byte order mark.
pub(crate) const BOM: &[u8] = b"\xEF\xBB\xBF";

/// The line terminator written to a log file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    Lf,
    CrLf,
}

impl LineEnding {
    /// The characters making up the line terminator.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

/// What is wrong or unusual about a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// Neither an entry, a comment nor blank; the line does not count.
    InvalidLine,
    /// An entry older than one on an earlier line.
    OutOfOrder,
    /// Bytes that are not UTF-8, shown as replacement characters.
    InvalidUtf8,
    /// The file starts with a byte order mark, which is skipped.
    ByteOrderMark,
    /// The line holds a NUL character, which text in UTF-8 hardly ever has: the
    /// file is probably UTF-16 without a byte order mark.
    NulCharacter,
}

/// A finding about one line of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Line number in the file, starting at 1.
    pub line: usize,
    pub kind: DiagnosticKind,
    /// Content of the line, without its terminator.
    pub text: String,
}

/// The contents of a log file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedLog {
    /// All valid entries, sorted by timestamp; equal ones keep their file order.
    pub entries: Vec<Entry>,
    /// Findings, sorted by line number.
    pub diagnostics: Vec<Diagnostic>,
    /// Style of the first line terminator, `None` if the file has none.
    /// A lone carriage return counts as [`LineEnding::Lf`].
    pub line_ending: Option<LineEnding>,
    /// Whether the last line lacks a terminator.
    pub needs_newline_before_append: bool,
}

impl ParsedLog {
    /// The entry with the latest timestamp.
    pub fn last_entry(&self) -> Option<&Entry> {
        self.entries.last()
    }
}

/// Parses the raw contents of a log file.
///
/// Never fails: whatever cannot be used is reported as a [`Diagnostic`].
pub fn parse_log(bytes: &[u8]) -> ParsedLog {
    let mut entries = Vec::new();
    let mut diagnostics = Vec::new();
    let mut line_ending = None;
    let mut latest: Option<NaiveDateTime> = None;

    let mut rest = bytes;
    if let Some(content) = bytes.strip_prefix(BOM) {
        rest = content;
        diagnostics.push(Diagnostic {
            line: 1,
            kind: DiagnosticKind::ByteOrderMark,
            text: String::from_utf8_lossy(split_line(content).0).into_owned(),
        });
    }

    let mut line = 0;
    while !rest.is_empty() {
        let (raw, ending, tail) = split_line(rest);
        rest = tail;
        line += 1;
        line_ending = line_ending.or(ending);

        // Decoding line by line attributes invalid bytes to the right line.
        let decoded = String::from_utf8_lossy(raw);
        let mut report = |kind| {
            diagnostics.push(Diagnostic {
                line,
                kind,
                text: decoded.to_string(),
            });
        };
        // The lossy conversion only allocates when it has to replace something.
        if matches!(decoded, Cow::Owned(_)) {
            report(DiagnosticKind::InvalidUtf8);
        }
        if decoded.contains('\0') {
            report(DiagnosticKind::NulCharacter);
        }

        let start = decoded.trim_start();
        if start.is_empty() || start.starts_with('#') {
            continue;
        }
        let Some((timestamp, text)) = parse_line(&decoded) else {
            report(DiagnosticKind::InvalidLine);
            continue;
        };
        if latest.is_some_and(|latest| timestamp < latest) {
            report(DiagnosticKind::OutOfOrder);
        }
        latest = latest.max(Some(timestamp));
        entries.push(Entry {
            line,
            timestamp,
            text: text.to_owned(),
        });
    }

    // A stable sort, like gtimelog's.
    entries.sort_by_key(|entry| entry.timestamp);

    ParsedLog {
        entries,
        diagnostics,
        line_ending,
        needs_newline_before_append: bytes.last().is_some_and(|b| !b"\r\n".contains(b)),
    }
}

/// Splits off the first line at `\r\n`, `\n` or a lone `\r`. Returns the line,
/// the style of its terminator if it has one, and the remaining bytes.
pub(crate) fn split_line(bytes: &[u8]) -> (&[u8], Option<LineEnding>, &[u8]) {
    let Some(end) = bytes.iter().position(|b| b"\r\n".contains(b)) else {
        return (bytes, None, &[]);
    };
    let ending = if bytes[end..].starts_with(b"\r\n") {
        LineEnding::CrLf
    } else {
        LineEnding::Lf
    };
    let tail = &bytes[end + ending.as_str().len()..];
    (&bytes[..end], Some(ending), tail)
}

/// Reads a line of the form `YYYY-MM-DD HH:MM: text`.
fn parse_line(line: &str) -> Option<(NaiveDateTime, &str)> {
    let (timestamp, text) = line.split_once(": ")?;
    Some((parse_timestamp(timestamp)?, text.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds_and_lines(log: &ParsedLog) -> Vec<(DiagnosticKind, usize)> {
        log.diagnostics.iter().map(|d| (d.kind, d.line)).collect()
    }

    #[test]
    fn parses_entries_and_properties() {
        let log = parse_log(b"2026-11-26 08:30: arrived\n2026-11-26 09:15: Projekt A: Review\n");
        assert_eq!(log.entries.len(), 2);
        assert_eq!(
            (log.entries[1].line, log.entries[1].text.as_str()),
            (2, "Projekt A: Review")
        );
        assert!(log.diagnostics.is_empty());
        assert_eq!(log.line_ending, Some(LineEnding::Lf));
        assert!(!log.needs_newline_before_append);
    }

    #[test]
    fn comments_and_blank_lines_are_silent_other_invalid_lines_are_reported() {
        let log = parse_log(
            b"# note\n\n   \nfoo\n2026-11-26 08:30 arrived\n## 2026-11-26 08:00: old\n2026-11-26 08:30: ok\n",
        );
        assert_eq!(
            log.entries.iter().map(|e| e.line).collect::<Vec<_>>(),
            vec![7]
        );
        assert_eq!(
            kinds_and_lines(&log),
            vec![
                (DiagnosticKind::InvalidLine, 4),
                (DiagnosticKind::InvalidLine, 5)
            ]
        );
        assert_eq!(log.diagnostics[0].text, "foo");
    }

    #[test]
    fn indented_entry_line_is_not_an_entry() {
        // gtimelog does not read it as an entry either: the part before ": " is not a timestamp.
        let log = parse_log(b"  2026-11-26 08:30: a\n2026-11-26 09:00: b\n");
        assert_eq!(
            log.entries.iter().map(|e| e.line).collect::<Vec<_>>(),
            vec![2]
        );
        assert_eq!(
            kinds_and_lines(&log),
            vec![(DiagnosticKind::InvalidLine, 1)]
        );
    }

    #[test]
    fn indented_comment_and_blank_lines_are_ignored() {
        let log = parse_log(b"  # note\n   \n2026-11-26 09:00: b\n");
        assert_eq!(log.entries.len(), 1);
        assert!(log.diagnostics.is_empty());
    }

    #[test]
    fn splits_at_first_colon_space_and_trims_text() {
        assert_eq!(
            parse_log(b"2026-11-26 09:00:   A: B  \n").entries[0].text,
            "A: B"
        );
    }

    #[test]
    fn sorts_stably_and_reports_out_of_order() {
        let log = parse_log(b"2026-11-26 09:00: a\n2026-11-26 08:00: b\n2026-11-26 09:00: c\n");
        assert_eq!(
            log.entries
                .iter()
                .map(|e| e.text.as_str())
                .collect::<Vec<_>>(),
            vec!["b", "a", "c"]
        );
        assert_eq!(kinds_and_lines(&log), vec![(DiagnosticKind::OutOfOrder, 2)]);
    }

    #[test]
    fn handles_crlf_and_lone_cr() {
        let log = parse_log(b"2026-11-26 08:30: a\r\n2026-11-26 09:00: b\r\n");
        assert_eq!(log.line_ending, Some(LineEnding::CrLf));
        assert_eq!(log.entries[0].text, "a");
        assert_eq!(
            parse_log(b"2026-11-26 08:30: a\r2026-11-26 09:00: b\r")
                .entries
                .len(),
            2
        );
    }

    #[test]
    fn ignores_bom_but_reports_it() {
        let log = parse_log(b"\xEF\xBB\xBF2026-11-26 08:30: arrived\n");
        assert_eq!(log.entries.len(), 1);
        assert_eq!(
            kinds_and_lines(&log),
            vec![(DiagnosticKind::ByteOrderMark, 1)]
        );
    }

    #[test]
    fn tolerates_invalid_utf8_per_line() {
        let log = parse_log(b"2026-11-26 08:30: caf\xE9\n2026-11-26 09:00: ok\n");
        assert_eq!(log.entries[0].text, "caf\u{FFFD}");
        assert_eq!(
            kinds_and_lines(&log),
            vec![(DiagnosticKind::InvalidUtf8, 1)]
        );
    }

    #[test]
    fn reports_nul_characters_as_a_sign_of_utf16_without_bom() {
        // UTF-16LE without a byte order mark: valid UTF-8, but full of NULs.
        let text = "2026-11-26 08:30: arrived\n# note\n";
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let log = parse_log(&utf16);
        assert!(log.entries.is_empty());
        assert_eq!(
            kinds_and_lines(&log),
            vec![
                (DiagnosticKind::NulCharacter, 1),
                (DiagnosticKind::InvalidLine, 1),
                (DiagnosticKind::NulCharacter, 2),
                (DiagnosticKind::InvalidLine, 2),
                // The NUL that follows the last line feed.
                (DiagnosticKind::NulCharacter, 3),
                (DiagnosticKind::InvalidLine, 3),
            ]
        );
    }

    #[test]
    fn a_nul_character_does_not_cost_an_entry() {
        let log = parse_log(b"2026-11-26 08:30: a\0b\n");
        assert_eq!(log.entries[0].text, "a\0b");
        assert_eq!(
            kinds_and_lines(&log),
            vec![(DiagnosticKind::NulCharacter, 1)]
        );
    }

    #[test]
    fn detects_missing_final_newline() {
        assert!(parse_log(b"2026-11-26 08:30: a").needs_newline_before_append);
        assert!(!parse_log(b"").needs_newline_before_append);
        assert_eq!(parse_log(b"2026-11-26 08:30: a").line_ending, None);
        assert_eq!(parse_log(b"").line_ending, None);
    }

    #[test]
    fn last_entry_is_latest_timestamp() {
        let log = parse_log(b"2026-11-26 09:00: late\n2026-11-25 17:00: early\n");
        assert_eq!(log.last_entry().unwrap().text, "late");
        assert_eq!(parse_log(b"# nothing yet\n").last_entry(), None);
    }

    #[test]
    fn needs_colon_space_even_if_the_text_is_empty() {
        let log = parse_log(b"2026-11-26 08:30: \n2026-11-26 09:00:\n");
        assert_eq!(log.entries.len(), 1);
        assert_eq!((log.entries[0].line, log.entries[0].text.as_str()), (1, ""));
        assert_eq!(
            kinds_and_lines(&log),
            vec![(DiagnosticKind::InvalidLine, 2)]
        );
    }

    #[test]
    fn out_of_order_compares_with_latest_of_all_previous_entries() {
        // Line 3 is later than line 2 but still earlier than line 1.
        let log = parse_log(b"2026-11-26 10:00: a\n2026-11-26 08:00: b\n2026-11-26 09:00: c\n");
        assert_eq!(
            kinds_and_lines(&log),
            vec![
                (DiagnosticKind::OutOfOrder, 2),
                (DiagnosticKind::OutOfOrder, 3)
            ]
        );
    }

    #[test]
    fn first_line_ending_decides_and_all_styles_separate_lines() {
        let crlf_first = parse_log(b"# a\r\n2026-11-26 08:30: b\n2026-11-26 09:00: c\r");
        assert_eq!(crlf_first.line_ending, Some(LineEnding::CrLf));
        assert_eq!(
            crlf_first
                .entries
                .iter()
                .map(|e| (e.line, e.text.as_str()))
                .collect::<Vec<_>>(),
            vec![(2, "b"), (3, "c")]
        );
        assert!(!crlf_first.needs_newline_before_append);

        assert_eq!(parse_log(b"a\nb\r\n").line_ending, Some(LineEnding::Lf));
        assert_eq!(parse_log(b"a\rb\r\n").line_ending, Some(LineEnding::Lf));
    }

    #[test]
    fn line_ending_as_str() {
        assert_eq!(LineEnding::Lf.as_str(), "\n");
        assert_eq!(LineEnding::CrLf.as_str(), "\r\n");
    }

    #[test]
    fn bom_is_only_recognised_at_the_start_of_the_file() {
        let log = parse_log(b"# a\n\xEF\xBB\xBF2026-11-26 08:30: b\n");
        assert!(log.entries.is_empty());
        assert_eq!(
            kinds_and_lines(&log),
            vec![(DiagnosticKind::InvalidLine, 2)]
        );
    }

    #[test]
    fn file_with_only_a_bom_needs_newline_before_append() {
        // gtimelog cannot read an entry on the same line as the byte order mark.
        let log = parse_log(b"\xEF\xBB\xBF");
        assert!(log.needs_newline_before_append);
        assert_eq!(log.line_ending, None);
        assert_eq!(
            kinds_and_lines(&log),
            vec![(DiagnosticKind::ByteOrderMark, 1)]
        );
    }

    #[test]
    fn reports_every_finding_with_line_content_in_line_order() {
        let log = parse_log(
            b"\xEF\xBB\xBF# caf\xE9\r\n2026-11-26 09:00: a\r\nb\xE9d\r\n2026-11-26 08:00: c\xE9\r\n",
        );
        let found: Vec<_> = log
            .diagnostics
            .iter()
            .map(|d| (d.line, d.kind, d.text.as_str()))
            .collect();
        assert_eq!(
            found,
            vec![
                (1, DiagnosticKind::ByteOrderMark, "# caf\u{FFFD}"),
                (1, DiagnosticKind::InvalidUtf8, "# caf\u{FFFD}"),
                (3, DiagnosticKind::InvalidUtf8, "b\u{FFFD}d"),
                (3, DiagnosticKind::InvalidLine, "b\u{FFFD}d"),
                (
                    4,
                    DiagnosticKind::InvalidUtf8,
                    "2026-11-26 08:00: c\u{FFFD}"
                ),
                (4, DiagnosticKind::OutOfOrder, "2026-11-26 08:00: c\u{FFFD}"),
            ]
        );
    }

    #[test]
    fn replacement_character_in_valid_utf8_is_not_reported() {
        let log = parse_log("2026-11-26 08:30: \u{FFFD}\n".as_bytes());
        assert!(log.diagnostics.is_empty());
    }
}
