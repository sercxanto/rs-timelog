//! Building what the main window shows from the contents of the log file.

use std::path::Path;

use chrono::{Days, NaiveDate, NaiveTime};
use timelog_core::{
    Diagnostic, DiagnosticKind, EntryKind, ParsedLog, TimedEntry, Window, format_hhmm,
    timed_entries, totals,
};
use timelog_file::LogFileStatus;

use crate::dto::{
    DayEntryView, DayView, DiagnosticKindView, DiagnosticView, EntryKindView, LogFileStatusView,
    TotalsView,
};

/// How many characters of a line a diagnostic shows.
const DIAGNOSTIC_TEXT_LIMIT: usize = 200;

/// Where a view comes from, and what is wrong there apart from lines of the log.
pub struct Source<'a> {
    pub log_path: &'a Path,
    pub log_file_status: LogFileStatus,
    /// Why the settings file cannot be used, if it cannot.
    pub settings_error: Option<String>,
    /// Whether new entries are refused.
    pub adding_disabled: bool,
}

/// The view of the virtual day `date`, `today` being the current one and `vm`
/// the virtual midnight.
///
/// `date` must not be the first or the last day [`NaiveDate`] can hold.
pub fn build_day_view(
    log: &ParsedLog,
    date: NaiveDate,
    today: NaiveDate,
    vm: NaiveTime,
    source: Source,
) -> DayView {
    let entries = timed_entries(&log.entries, Window::day(date, vm), vm);
    let sums = totals(&entries);
    DayView {
        date: date.to_string(),
        prev_date: (date - Days::new(1)).to_string(),
        next_date: (date + Days::new(1)).to_string(),
        is_today: date == today,
        log_path: source.log_path.display().to_string(),
        log_file_status: match source.log_file_status {
            LogFileStatus::Exists => LogFileStatusView::Exists,
            LogFileStatus::Missing => LogFileStatusView::Missing,
            LogFileStatus::FolderMissing => LogFileStatusView::FolderMissing,
        },
        entries: entries.into_iter().map(entry_view).collect(),
        totals: TotalsView {
            work_minutes: sums.work_minutes(),
            slack_minutes: sums.slack_minutes(),
        },
        diagnostics: log.diagnostics.iter().map(diagnostic_view).collect(),
        settings_error: source.settings_error,
        adding_disabled: source.adding_disabled,
    }
}

fn entry_view(entry: TimedEntry) -> DayEntryView {
    DayEntryView {
        line: entry.line,
        time: format_hhmm(entry.end.time()),
        duration_minutes: (!entry.is_day_start).then(|| entry.duration.num_minutes()),
        text: entry.text,
        kind: match entry.kind {
            EntryKind::Work => EntryKindView::Work,
            EntryKind::Slack => EntryKindView::Slack,
            EntryKind::Ignored => EntryKindView::Ignored,
        },
    }
}

fn diagnostic_view(diagnostic: &Diagnostic) -> DiagnosticView {
    DiagnosticView {
        line: diagnostic.line,
        kind: match diagnostic.kind {
            DiagnosticKind::InvalidLine => DiagnosticKindView::InvalidLine,
            DiagnosticKind::OutOfOrder => DiagnosticKindView::OutOfOrder,
            DiagnosticKind::InvalidUtf8 => DiagnosticKindView::InvalidUtf8,
            DiagnosticKind::ByteOrderMark => DiagnosticKindView::ByteOrderMark,
        },
        text: diagnostic
            .text
            .chars()
            .take(DIAGNOSTIC_TEXT_LIMIT)
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use timelog_core::parse_log;

    use super::*;
    use crate::dto::{DiagnosticKindView, DiagnosticView, EntryKindView, TotalsView};

    const SAMPLE: &str = "\
2026-11-25 17:00: Projekt A: Abschluss
2026-11-26 01:30: spät noch was
2026-11-26 08:30: arrived
2026-11-26 09:15: Projekt A: Review
2026-11-26 10:00: Mail
2026-11-26 10:20: Kaffee **
2026-11-26 10:30: Urlaubsplanung ***
2026-11-26 11:00: Projekt B
";

    fn d(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    /// An existing log file, with nothing wrong around it.
    fn source() -> Source<'static> {
        Source {
            log_path: Path::new("/logs/timelog.txt"),
            log_file_status: LogFileStatus::Exists,
            settings_error: None,
            adding_disabled: false,
        }
    }

    /// The view of `log` for `date` as seen on the 26th, with the default
    /// virtual midnight.
    fn view_of(log: &str, date: NaiveDate) -> DayView {
        build_day_view(
            &parse_log(log.as_bytes()),
            date,
            d(2026, 11, 26),
            NaiveTime::from_hms_opt(2, 0, 0).unwrap(),
            source(),
        )
    }

    #[test]
    fn names_the_day_its_neighbours_and_the_file() {
        let view = view_of(SAMPLE, d(2026, 11, 26));
        assert_eq!(view.date, "2026-11-26");
        assert_eq!(view.prev_date, "2026-11-25");
        assert_eq!(view.next_date, "2026-11-27");
        assert!(view.is_today);
        assert_eq!(view.log_path, "/logs/timelog.txt");
        assert_eq!(view.settings_error, None);
    }

    #[test]
    fn another_day_is_not_today_and_neighbours_cross_month_and_year() {
        let view = view_of(SAMPLE, d(2026, 12, 31));
        assert!(!view.is_today);
        assert_eq!(
            (view.prev_date.as_str(), view.next_date.as_str()),
            ("2026-12-30", "2027-01-01")
        );
        assert_eq!(view_of(SAMPLE, d(2027, 3, 1)).prev_date, "2027-02-28");
    }

    #[test]
    fn lists_the_entries_of_the_day_with_end_time_and_duration() {
        let view = view_of(SAMPLE, d(2026, 11, 26));
        let rows: Vec<_> = view
            .entries
            .iter()
            .map(|e| (e.line, e.time.as_str(), e.duration_minutes, e.text.as_str()))
            .collect();
        assert_eq!(
            rows,
            [
                (3, "08:30", None, "arrived"),
                (4, "09:15", Some(45), "Projekt A: Review"),
                (5, "10:00", Some(45), "Mail"),
                (6, "10:20", Some(20), "Kaffee **"),
                (7, "10:30", Some(10), "Urlaubsplanung ***"),
                (8, "11:00", Some(30), "Projekt B"),
            ]
        );
    }

    #[test]
    fn tells_the_kinds_of_the_entries_and_sums_them_up() {
        use EntryKindView::{Ignored, Slack, Work};

        let view = view_of(SAMPLE, d(2026, 11, 26));
        assert_eq!(
            view.entries.iter().map(|e| e.kind).collect::<Vec<_>>(),
            [Work, Work, Work, Slack, Ignored, Work]
        );
        assert_eq!(
            view.totals,
            TotalsView {
                work_minutes: 120,
                slack_minutes: 20
            }
        );
    }

    #[test]
    fn the_virtual_midnight_decides_what_belongs_to_the_day() {
        let view = view_of(SAMPLE, d(2026, 11, 25));
        assert_eq!(
            view.entries
                .iter()
                .map(|e| e.time.as_str())
                .collect::<Vec<_>>(),
            ["17:00", "01:30"]
        );
        assert_eq!(view.totals.work_minutes, 510);
        let midnight = build_day_view(
            &parse_log(SAMPLE.as_bytes()),
            d(2026, 11, 25),
            d(2026, 11, 26),
            NaiveTime::MIN,
            source(),
        );
        assert_eq!(midnight.entries.len(), 1);
    }

    #[test]
    fn an_empty_day_has_no_entries_and_zero_totals() {
        let view = view_of(SAMPLE, d(2026, 11, 1));
        assert!(view.entries.is_empty());
        assert_eq!(
            view.totals,
            TotalsView {
                work_minutes: 0,
                slack_minutes: 0
            }
        );
    }

    #[test]
    fn reports_every_kind_of_diagnostic_for_any_day() {
        use DiagnosticKindView::{ByteOrderMark, InvalidLine, InvalidUtf8, OutOfOrder};

        let log = parse_log(
            b"\xEF\xBB\xBF2026-11-26 09:00: a\nnonsense\n2026-11-26 08:00: b\n# caf\xE9\n",
        );
        let view = build_day_view(
            &log,
            d(2026, 1, 1),
            d(2026, 11, 26),
            NaiveTime::MIN,
            source(),
        );
        let found: Vec<_> = view.diagnostics.iter().map(|d| (d.line, d.kind)).collect();
        assert_eq!(
            found,
            [
                (1, ByteOrderMark),
                (2, InvalidLine),
                (3, OutOfOrder),
                (4, InvalidUtf8),
            ]
        );
        assert_eq!(view.diagnostics[1].text, "nonsense");
    }

    #[test]
    fn long_diagnostic_text_is_cut_to_200_characters() {
        // Two bytes per character: counting bytes would cut elsewhere.
        let line = "ä".repeat(300);
        let view = view_of(&line, d(2026, 11, 26));
        assert_eq!(
            view.diagnostics,
            [DiagnosticView {
                line: 1,
                kind: DiagnosticKindView::InvalidLine,
                text: "ä".repeat(200),
            }]
        );
        let short = "ö".repeat(200);
        assert_eq!(view_of(&short, d(2026, 11, 26)).diagnostics[0].text, short);
    }

    /// The view of an empty log from `source`.
    fn view_from(source: Source) -> DayView {
        build_day_view(
            &parse_log(b""),
            d(2026, 11, 26),
            d(2026, 11, 26),
            NaiveTime::MIN,
            source,
        )
    }

    #[test]
    fn passes_the_settings_error_on() {
        let view = view_from(Source {
            settings_error: Some("broken".to_string()),
            ..source()
        });
        assert_eq!(view.settings_error.as_deref(), Some("broken"));
        assert!(!view.adding_disabled);
    }

    #[test]
    fn says_whether_adding_is_disabled() {
        let view = view_from(Source {
            adding_disabled: true,
            ..source()
        });
        assert!(view.adding_disabled);
        assert!(!view_from(source()).adding_disabled);
    }

    #[test]
    fn says_whether_the_log_file_is_there() {
        for (log_file_status, shown) in [
            (LogFileStatus::Exists, LogFileStatusView::Exists),
            (LogFileStatus::Missing, LogFileStatusView::Missing),
            (
                LogFileStatus::FolderMissing,
                LogFileStatusView::FolderMissing,
            ),
        ] {
            let view = view_from(Source {
                log_file_status,
                ..source()
            });
            assert_eq!(view.log_file_status, shown);
        }
    }
}
