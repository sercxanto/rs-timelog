//! Choosing which part of a log file to archive: whole months of entries
//! older than a cutoff, as byte ranges of the file. No I/O happens here.

use std::ops::Range;

use chrono::{Datelike, Months, NaiveDate, NaiveDateTime, NaiveTime};

use crate::entry::Entry;
use crate::parse::{BOM, Diagnostic, DiagnosticKind, ParsedLog, parse_log, split_line};
use crate::time::virtual_day;

/// A calendar month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct YearMonth {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
}

/// What an archive run would move, for display before the user decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchiveDue {
    /// The oldest month with entries to archive.
    pub first: YearMonth,
    /// The newest month with entries to archive.
    pub last: YearMonth,
    /// How many entries would move.
    pub entries: usize,
}

/// The lines of one month, as they go into that month's archive file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveMonth {
    pub month: YearMonth,
    /// Bytes of the log that go to this month's file, line terminators included.
    pub range: Range<usize>,
    pub entries: usize,
    /// The earliest timestamp of the month's entries, whatever their position.
    pub earliest: NaiveDateTime,
    /// The latest timestamp of the month's entries, whatever their position.
    pub latest: NaiveDateTime,
}

/// The result of choosing: which bytes go to which month, and which are removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchivePlan {
    /// The months to archive, oldest first. Their ranges follow each other without gaps.
    pub months: Vec<ArchiveMonth>,
    /// The bytes removed from the log: from after the byte order mark, if any,
    /// to the end of the line of the last archived entry.
    pub cut: Range<usize>,
}

/// Why a log is not archived.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArchiveRefusal {
    /// The file starts with a UTF-16 byte order mark.
    Utf16,
    /// Invalid lines among the lines to archive.
    InvalidLines(Vec<Diagnostic>),
    /// Line numbers of entries that stand where archiving cannot tell which
    /// lines belong to them.
    Unsorted(Vec<usize>),
}

impl YearMonth {
    fn of(date: NaiveDate) -> Self {
        Self {
            year: date.year(),
            month: date.month(),
        }
    }
}

/// The first day that stays in the log when `keep_months` complete months
/// before the month of `today` are kept: the first day of the month that
/// many months before the month of `today`. Entries whose virtual day is
/// earlier are archived. `today` is the current virtual day.
pub fn archive_cutoff(today: NaiveDate, keep_months: u32) -> NaiveDate {
    today
        .with_day(1)
        .and_then(|first| first.checked_sub_months(Months::new(keep_months)))
        // Before the earliest representable date nothing is old enough.
        .unwrap_or(NaiveDate::MIN)
}

/// The oldest month that stays in the log, the one the cutoff starts.
pub fn oldest_kept_month(today: NaiveDate, keep_months: u32) -> YearMonth {
    YearMonth::of(archive_cutoff(today, keep_months))
}

/// What would be archived, judging by the valid entries of `log` alone.
///
/// Does not check whether [`plan_archive`] would refuse; it serves the notice
/// that something is due.
pub fn archive_due(log: &ParsedLog, cutoff: NaiveDate, vm: NaiveTime) -> Option<ArchiveDue> {
    let mut due: Option<ArchiveDue> = None;
    for entry in &log.entries {
        let day = virtual_day(entry.timestamp, vm);
        if day >= cutoff {
            continue;
        }
        let month = YearMonth::of(day);
        due = Some(match due {
            None => ArchiveDue {
                first: month,
                last: month,
                entries: 1,
            },
            Some(due) => ArchiveDue {
                first: due.first.min(month),
                last: due.last.max(month),
                entries: due.entries + 1,
            },
        });
    }
    due
}

/// Chooses what to archive from the raw contents of a log file.
///
/// Entries belong to the month of their virtual day; those whose virtual day
/// is before `cutoff` are archived. The lines to archive are a prefix of the
/// file (after a UTF-8 byte order mark, which stays): up to the end of the
/// line of the last archived entry. Each month gets the lines after the
/// previous month's last entry up to and including its own last entry, so
/// the first month also gets the lines before its first entry. All ranges are
/// byte ranges of `bytes`, line terminators included; nothing is altered, and
/// a last line without terminator stays without one.
///
/// `Ok(None)` if no entry is old enough. Refuses a UTF-16 file, invalid
/// lines inside the prefix, and entries whose month does not follow the
/// entries before them: an archived entry after a kept one, or an entry
/// after an entry of a later month. Unsorted entries within one month,
/// anything among the kept lines, invalid UTF-8 and invalid lines after the
/// cut do not block. If both kinds of refusal apply, the invalid lines are
/// reported.
pub fn plan_archive(
    bytes: &[u8],
    cutoff: NaiveDate,
    vm: NaiveTime,
) -> Result<Option<ArchivePlan>, ArchiveRefusal> {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(ArchiveRefusal::Utf16);
    }
    let log = parse_log(bytes);
    // Position order, as the entries of the log are sorted by time.
    let mut entries: Vec<&Entry> = log.entries.iter().collect();
    entries.sort_by_key(|entry| entry.line);
    let old = |entry: &Entry| virtual_day(entry.timestamp, vm) < cutoff;

    let Some(last_old) = entries.iter().rev().find(|entry| old(entry)) else {
        return Ok(None);
    };

    let invalid: Vec<Diagnostic> = log
        .diagnostics
        .iter()
        .filter(|d| d.kind == DiagnosticKind::InvalidLine && d.line <= last_old.line)
        .cloned()
        .collect();
    if !invalid.is_empty() {
        return Err(ArchiveRefusal::InvalidLines(invalid));
    }

    let mut unsorted = Vec::new();
    let mut kept_seen = false;
    let mut newest: Option<YearMonth> = None;
    for entry in &entries {
        if !old(entry) {
            kept_seen = true;
            continue;
        }
        let month = YearMonth::of(virtual_day(entry.timestamp, vm));
        if kept_seen || newest.is_some_and(|newest| month < newest) {
            unsorted.push(entry.line);
        }
        newest = newest.max(Some(month));
    }
    if !unsorted.is_empty() {
        return Err(ArchiveRefusal::Unsorted(unsorted));
    }

    // End offsets of the lines, numbered like the parser numbers them.
    let base = if bytes.starts_with(BOM) { BOM.len() } else { 0 };
    let mut line_ends = Vec::new();
    let mut rest = &bytes[base..];
    while !rest.is_empty() {
        rest = split_line(rest).2;
        line_ends.push(bytes.len() - rest.len());
    }

    // Without interleaving, the entries of one month follow each other.
    let mut months: Vec<ArchiveMonth> = Vec::new();
    for entry in entries.iter().filter(|entry| old(entry)) {
        let month = YearMonth::of(virtual_day(entry.timestamp, vm));
        let end = line_ends[entry.line - 1];
        match months.last_mut() {
            Some(last) if last.month == month => {
                last.range.end = end;
                last.entries += 1;
                last.earliest = last.earliest.min(entry.timestamp);
                last.latest = last.latest.max(entry.timestamp);
            }
            previous => {
                let start = previous.map_or(base, |previous| previous.range.end);
                months.push(ArchiveMonth {
                    month,
                    range: start..end,
                    entries: 1,
                    earliest: entry.timestamp,
                    latest: entry.timestamp,
                });
            }
        }
    }
    let cut = base..months.last().map_or(base, |last| last.range.end);
    Ok(Some(ArchivePlan { months, cut }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{DiagnosticKind, parse_log};
    use crate::time::DEFAULT_VIRTUAL_MIDNIGHT;

    const VM: NaiveTime = DEFAULT_VIRTUAL_MIDNIGHT;

    fn d(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    fn ym(year: i32, month: u32) -> YearMonth {
        YearMonth { year, month }
    }

    fn text<'a>(log: &'a [u8], range: &Range<usize>) -> &'a str {
        std::str::from_utf8(&log[range.clone()]).unwrap()
    }

    /// The month files and the rest of the log must add up to the original.
    fn assert_byte_exact(log: &[u8], plan: &ArchivePlan) {
        let base = plan.cut.start;
        let mut rebuilt = log[..base].to_vec();
        let mut next = base;
        for month in &plan.months {
            assert_eq!(month.range.start, next, "ranges leave a gap");
            assert!(month.range.end > month.range.start);
            rebuilt.extend_from_slice(&log[month.range.clone()]);
            next = month.range.end;
        }
        assert_eq!(next, plan.cut.end);
        rebuilt.extend_from_slice(&log[plan.cut.end..]);
        assert_eq!(rebuilt, log);
    }

    #[test]
    fn cutoff_keeps_the_given_number_of_complete_months() {
        assert_eq!(archive_cutoff(d(2026, 12, 8), 2), d(2026, 10, 1));
        assert_eq!(archive_cutoff(d(2027, 1, 31), 2), d(2026, 11, 1));
        assert_eq!(archive_cutoff(d(2026, 12, 8), 99), d(2018, 9, 1));
    }

    #[test]
    fn cutoff_crosses_year_boundaries_and_month_lengths() {
        assert_eq!(archive_cutoff(d(2026, 1, 15), 2), d(2025, 11, 1));
        assert_eq!(archive_cutoff(d(2026, 3, 31), 1), d(2026, 2, 1));
        assert_eq!(archive_cutoff(d(2024, 3, 31), 1), d(2024, 2, 1));
        assert_eq!(archive_cutoff(d(2026, 12, 1), 12), d(2025, 12, 1));
    }

    #[test]
    fn cutoff_before_the_supported_years_archives_nothing() {
        assert_eq!(archive_cutoff(NaiveDate::MIN, 99), NaiveDate::MIN);
        let cutoff = archive_cutoff(d(1, 1, 1), 99);
        assert!(cutoff < d(1, 1, 1));
        let log = b"0001-01-01 08:00: arrived\n";
        assert_eq!(plan_archive(log, cutoff, VM), Ok(None));
    }

    #[test]
    fn oldest_kept_month_is_the_month_of_the_cutoff() {
        assert_eq!(oldest_kept_month(d(2026, 12, 8), 2), ym(2026, 10));
        assert_eq!(oldest_kept_month(d(2027, 1, 31), 2), ym(2026, 11));
        assert_eq!(oldest_kept_month(d(2026, 1, 1), 1), ym(2025, 12));
    }

    #[test]
    fn year_month_orders_by_year_then_month() {
        assert!(ym(2025, 12) < ym(2026, 1));
        assert!(ym(2026, 2) < ym(2026, 10));
    }

    #[test]
    fn nothing_before_the_cutoff_plans_nothing() {
        let log = b"2026-10-01 08:00: arrived\n2026-10-01 09:00: Mail\n";
        assert_eq!(plan_archive(log, d(2026, 10, 1), VM), Ok(None));
        assert_eq!(archive_due(&parse_log(log), d(2026, 10, 1), VM), None);
    }

    #[test]
    fn months_are_split_at_their_last_entry() {
        let log = b"# header\n2026-08-03 08:00: arrived\n2026-08-03 09:00: A\n\n2026-09-01 08:00: arrived\n# note\n\n2026-10-01 08:00: arrived\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(
            text(log, &plan.months[0].range),
            "# header\n2026-08-03 08:00: arrived\n2026-08-03 09:00: A\n"
        );
        assert_eq!(
            text(log, &plan.months[1].range),
            "\n2026-09-01 08:00: arrived\n"
        );
        assert_eq!(plan.cut, 0..plan.months[1].range.end);
        assert_eq!(
            &log[plan.cut.end..],
            b"# note\n\n2026-10-01 08:00: arrived\n"
        );
        assert_eq!((plan.months[0].entries, plan.months[1].entries), (2, 1));
        assert_eq!(
            (plan.months[0].month, plan.months[1].month),
            (ym(2026, 8), ym(2026, 9))
        );
        assert_byte_exact(log, &plan);
    }

    #[test]
    fn comments_and_blank_lines_between_entries_of_one_month_stay_with_the_month() {
        let log = b"2026-09-01 08:00: arrived\n# lunch\n\n2026-09-01 12:00: A\n\n# tail\n2026-10-01 08:00: arrived\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(plan.months.len(), 1);
        assert_eq!(
            text(log, &plan.months[0].range),
            "2026-09-01 08:00: arrived\n# lunch\n\n2026-09-01 12:00: A\n"
        );
        assert_eq!(
            &log[plan.cut.end..],
            b"\n# tail\n2026-10-01 08:00: arrived\n"
        );
        assert_byte_exact(log, &plan);
    }

    #[test]
    fn months_across_a_year_boundary_are_separate() {
        let log = b"2025-12-31 08:00: a\n2026-01-01 08:00: b\n2026-05-01 08:00: c\n";
        let plan = plan_archive(log, d(2026, 5, 1), VM).unwrap().unwrap();
        let months: Vec<_> = plan.months.iter().map(|m| m.month).collect();
        assert_eq!(months, vec![ym(2025, 12), ym(2026, 1)]);
    }

    #[test]
    fn entry_before_virtual_midnight_goes_to_previous_month() {
        let log = b"2026-09-30 08:00: arrived\n2026-10-01 01:30: late\n2026-10-01 08:00: arrived\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(plan.months.len(), 1);
        assert_eq!(plan.months[0].month, ym(2026, 9));
        assert_eq!(plan.months[0].entries, 2);
        assert_eq!(&log[plan.cut.end..], b"2026-10-01 08:00: arrived\n");
    }

    #[test]
    fn virtual_midnight_before_the_new_year_belongs_to_december() {
        let log = b"2026-01-01 01:30: late\n2026-02-01 08:00: arrived\n";
        let plan = plan_archive(log, d(2026, 1, 1), VM).unwrap().unwrap();
        assert_eq!(plan.months[0].month, ym(2025, 12));
        // With a virtual midnight at 00:00 the same entry is already January.
        let midnight = NaiveTime::MIN;
        assert_eq!(plan_archive(log, d(2026, 1, 1), midnight), Ok(None));
    }

    #[test]
    fn entry_at_virtual_midnight_belongs_to_the_new_month() {
        let log = b"2026-10-01 02:00: arrived\n";
        assert_eq!(plan_archive(log, d(2026, 10, 1), VM), Ok(None));
    }

    #[test]
    fn bom_stays_out_of_the_cut() {
        let log = b"\xEF\xBB\xBF2026-09-01 08:00: arrived\n2026-10-01 08:00: arrived\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(plan.cut.start, 3);
        assert_eq!(plan.months[0].range.start, 3);
        assert_byte_exact(log, &plan);
    }

    #[test]
    fn bom_with_everything_old_leaves_only_the_bom() {
        let log = b"\xEF\xBB\xBF# c\n2026-09-01 08:00: arrived";
        let plan = plan_archive(log, d(2026, 12, 1), VM).unwrap().unwrap();
        assert_eq!(plan.cut, 3..log.len());
        assert_eq!(
            text(log, &plan.months[0].range),
            "# c\n2026-09-01 08:00: arrived"
        );
        assert_byte_exact(log, &plan);
    }

    #[test]
    fn bom_alone_or_with_nothing_due_plans_nothing() {
        assert_eq!(plan_archive(b"\xEF\xBB\xBF", d(2026, 10, 1), VM), Ok(None));
        let log = b"\xEF\xBB\xBF2026-10-01 08:00: a\n";
        assert_eq!(plan_archive(log, d(2026, 10, 1), VM), Ok(None));
    }

    #[test]
    fn all_entries_old_cuts_whole_file() {
        let log = b"2026-09-01 08:00: arrived\n2026-09-01 09:00: A";
        let plan = plan_archive(log, d(2026, 12, 1), VM).unwrap().unwrap();
        assert_eq!(plan.cut, 0..log.len());
        assert_eq!(plan.months[0].range, 0..log.len());
    }

    #[test]
    fn trailing_comments_after_the_last_old_entry_stay() {
        let log = b"2026-09-01 08:00: arrived\n# note\n";
        let plan = plan_archive(log, d(2026, 12, 1), VM).unwrap().unwrap();
        assert_eq!(plan.cut, 0..26);
        assert_eq!(&log[plan.cut.end..], b"# note\n");
    }

    #[test]
    fn empty_files_and_files_without_entries_plan_nothing() {
        for log in [&b""[..], b"# only a note\n\n", b"\n\n", b"nonsense\n"] {
            assert_eq!(plan_archive(log, d(2026, 10, 1), VM), Ok(None), "{log:?}");
        }
    }

    #[test]
    fn crlf_log_is_split_byte_for_byte() {
        let log = b"# h\r\n2026-08-03 08:00: a\r\n\r\n2026-09-01 08:00: b\r\n2026-09-01 09:00: c\r\n# n\r\n2026-10-01 08:00: d\r\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(
            text(log, &plan.months[0].range),
            "# h\r\n2026-08-03 08:00: a\r\n"
        );
        assert_eq!(
            text(log, &plan.months[1].range),
            "\r\n2026-09-01 08:00: b\r\n2026-09-01 09:00: c\r\n"
        );
        assert_eq!(&log[plan.cut.end..], b"# n\r\n2026-10-01 08:00: d\r\n");
        assert_byte_exact(log, &plan);
    }

    #[test]
    fn mixed_and_lone_cr_line_endings_are_kept_and_counted_like_the_parser() {
        let log =
            b"2026-08-03 08:00: a\r\n2026-09-01 08:00: b\n2026-09-01 09:00: c\rnonsense\r2026-10-01 08:00: d\n";
        // Line 4 is invalid but lies after the last archived entry (line 3).
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(text(log, &plan.months[0].range), "2026-08-03 08:00: a\r\n");
        assert_eq!(
            text(log, &plan.months[1].range),
            "2026-09-01 08:00: b\n2026-09-01 09:00: c\r"
        );
        assert_eq!(&log[plan.cut.end..], b"nonsense\r2026-10-01 08:00: d\n");
        assert_byte_exact(log, &plan);

        // The same line, now inside the prefix, is reported with the parser's number.
        let inside = b"2026-08-03 08:00: a\r\n2026-09-01 08:00: b\nnonsense\r2026-09-02 09:00: c\r\n2026-10-01 08:00: d\n";
        let Err(ArchiveRefusal::InvalidLines(lines)) = plan_archive(inside, d(2026, 10, 1), VM)
        else {
            panic!("expected a refusal");
        };
        assert_eq!(lines.len(), 1);
        assert_eq!((lines[0].line, lines[0].text.as_str()), (3, "nonsense"));
    }

    #[test]
    fn unterminated_last_line_that_is_kept_is_left_alone() {
        let log = b"2026-09-01 08:00: a\n2026-10-01 08:00: b";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(plan.cut, 0..20);
        assert_eq!(&log[plan.cut.end..], b"2026-10-01 08:00: b");
    }

    #[test]
    fn refuses_utf16_invalid_lines_in_prefix_and_interleaving() {
        assert_eq!(
            plan_archive(b"\xFF\xFEx", d(2026, 10, 1), VM),
            Err(ArchiveRefusal::Utf16)
        );
        let invalid = b"2026-09-01 08:00: arrived\nnonsense\n2026-09-01 09:00: A\n2026-10-01 08:00: arrived\n";
        assert!(matches!(
            plan_archive(invalid, d(2026, 10, 1), VM),
            Err(ArchiveRefusal::InvalidLines(l)) if l[0].line == 2
        ));
        let across = b"2026-10-01 08:00: arrived\n2026-09-01 08:00: arrived\n";
        assert_eq!(
            plan_archive(across, d(2026, 10, 1), VM),
            Err(ArchiveRefusal::Unsorted(vec![2]))
        );
        let months =
            b"2026-09-01 08:00: arrived\n2026-08-01 08:00: arrived\n2026-10-01 08:00: arrived\n";
        assert_eq!(
            plan_archive(months, d(2026, 10, 1), VM),
            Err(ArchiveRefusal::Unsorted(vec![2]))
        );
    }

    #[test]
    fn utf16_is_refused_in_either_byte_order_even_when_nothing_is_due() {
        for bom in [&b"\xFF\xFE"[..], b"\xFE\xFF"] {
            assert_eq!(
                plan_archive(bom, d(2026, 10, 1), VM),
                Err(ArchiveRefusal::Utf16)
            );
        }
    }

    #[test]
    fn invalid_lines_are_refused_anywhere_in_the_prefix_and_all_are_named() {
        // Before the first entry, between months and after the first month's last entry.
        let log =
            b"nonsense\n2026-08-03 08:00: a\nx\n2026-09-01 08:00: b\ny\n2026-10-01 08:00: c\n";
        let Err(ArchiveRefusal::InvalidLines(lines)) = plan_archive(log, d(2026, 10, 1), VM) else {
            panic!("expected a refusal");
        };
        assert_eq!(
            lines.iter().map(|l| (l.line, l.kind)).collect::<Vec<_>>(),
            vec![
                (1, DiagnosticKind::InvalidLine),
                (3, DiagnosticKind::InvalidLine)
            ]
        );
    }

    #[test]
    fn a_timestamp_that_does_not_exist_is_an_invalid_line_not_a_skipped_one() {
        let log =
            b"2026-09-01 08:00: a\n2026-09-31 08:00: b\n2026-09-02 08:00: c\n2026-10-01 08:00: d\n";
        assert!(matches!(
            plan_archive(log, d(2026, 10, 1), VM),
            Err(ArchiveRefusal::InvalidLines(l)) if l.len() == 1 && l[0].line == 2
        ));
    }

    #[test]
    fn invalid_line_right_after_the_last_archived_entry_is_allowed() {
        let log = b"2026-09-01 08:00: a\nnonsense\n2026-10-01 08:00: b\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(&log[plan.cut.end..], b"nonsense\n2026-10-01 08:00: b\n");
    }

    #[test]
    fn every_entry_after_a_kept_one_that_belongs_to_an_archived_month_is_named() {
        let log = b"2026-09-01 08:00: a\n2026-10-05 08:00: b\n2026-09-02 08:00: c\n# x\n2026-08-30 08:00: d\n2026-10-06 08:00: e\n";
        assert_eq!(
            plan_archive(log, d(2026, 10, 1), VM),
            Err(ArchiveRefusal::Unsorted(vec![3, 5]))
        );
    }

    #[test]
    fn an_older_month_after_a_newer_one_is_named_but_returning_to_the_newer_is_fine() {
        let log =
            b"2026-09-01 08:00: a\n2026-08-01 08:00: b\n2026-09-02 08:00: c\n2026-10-01 08:00: d\n";
        assert_eq!(
            plan_archive(log, d(2026, 10, 1), VM),
            Err(ArchiveRefusal::Unsorted(vec![2]))
        );
    }

    #[test]
    fn invalid_lines_are_reported_before_unsorted_entries() {
        let log = b"2026-10-01 08:00: a\nnonsense\n2026-09-01 08:00: b\n";
        assert!(matches!(
            plan_archive(log, d(2026, 10, 1), VM),
            Err(ArchiveRefusal::InvalidLines(_))
        ));
    }

    #[test]
    fn allowed_irregularities_do_not_block() {
        // unsorted within one archived month, unsorted within kept months, invalid line after the cut, invalid UTF-8
        let log = b"2026-09-02 08:00: arrived\n2026-09-01 08:00: x\xFF\n2026-10-02 08:00: a\n2026-10-01 08:00: b\nnonsense\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(plan.months[0].entries, 2);
        assert_eq!(plan.months[0].earliest.date(), d(2026, 9, 1));
        assert_eq!(plan.months[0].latest.date(), d(2026, 9, 2));
        assert_byte_exact(log, &plan);
    }

    #[test]
    fn invalid_utf8_in_comments_and_kept_lines_is_copied_unchanged() {
        let log = b"# caf\xE9\n2026-09-01 08:00: arrived\n# \xFF\xFE\n2026-10-01 08:00: caf\xE9\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(&log[plan.months[0].range.clone()], &log[..33]);
        assert!(log[plan.cut.end..].starts_with(b"# \xFF\xFE\n"));
        assert_byte_exact(log, &plan);
    }

    #[test]
    fn a_utf16_mark_inside_the_file_is_just_an_invalid_line() {
        let log = b"2026-09-01 08:00: a\n\xFF\xFEx\n2026-10-01 08:00: b\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(plan.cut, 0..20);
    }

    #[test]
    fn earliest_and_latest_ignore_the_position_in_the_file() {
        let log =
            b"2026-09-15 08:00: a\n2026-09-03 09:30: b\n2026-09-20 17:45: c\n2026-10-01 08:00: d\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        let month = &plan.months[0];
        assert_eq!(month.earliest, d(2026, 9, 3).and_hms_opt(9, 30, 0).unwrap());
        assert_eq!(month.latest, d(2026, 9, 20).and_hms_opt(17, 45, 0).unwrap());
    }

    #[test]
    fn entries_that_are_kept_by_the_cutoff_are_never_archived_even_in_the_future() {
        let log = b"2026-09-01 08:00: a\n2099-01-01 08:00: future\n";
        let plan = plan_archive(log, d(2026, 10, 1), VM).unwrap().unwrap();
        assert_eq!(&log[plan.cut.end..], b"2099-01-01 08:00: future\n");
    }

    #[test]
    fn due_counts_months_and_entries() {
        let log = parse_log(
            b"2017-01-02 08:00: arrived\n2026-09-01 08:00: arrived\n2026-09-01 09:00: A\n2026-10-01 08:00: arrived\n",
        );
        assert_eq!(
            archive_due(&log, d(2026, 10, 1), VM),
            Some(ArchiveDue {
                first: ym(2017, 1),
                last: ym(2026, 9),
                entries: 3
            })
        );
    }

    #[test]
    fn due_ignores_position_invalid_lines_and_empty_logs() {
        let log =
            parse_log(b"2026-10-01 08:00: a\nnonsense\n2026-09-30 08:00: b\n2026-09-02 08:00: c\n");
        assert_eq!(
            archive_due(&log, d(2026, 10, 1), VM),
            Some(ArchiveDue {
                first: ym(2026, 9),
                last: ym(2026, 9),
                entries: 2
            })
        );
        assert_eq!(archive_due(&parse_log(b""), d(2026, 10, 1), VM), None);
    }

    #[test]
    fn due_counts_the_entry_before_virtual_midnight_in_the_previous_month() {
        let log = parse_log(b"2026-10-01 01:30: late\n");
        assert_eq!(
            archive_due(&log, d(2026, 10, 1), VM),
            Some(ArchiveDue {
                first: ym(2026, 9),
                last: ym(2026, 9),
                entries: 1
            })
        );
    }
}
