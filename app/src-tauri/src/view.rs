//! Building what the main window shows from the contents of the log file.

use std::path::Path;

use chrono::{Datelike, Days, NaiveDate, NaiveTime};
use timelog_core::{
    ActivityRows, Diagnostic, DiagnosticKind, Direction, EntryKind, Language, ParsedLog, Period,
    Settings, TimedEntry, Totals, Window, activity_view, format_hhmm, timed_entries, virtual_day,
};
use timelog_file::LogFileStatus;

use crate::dto::{
    ActivityGroupView, DayEntryView, DayView, DiagnosticKindView, DiagnosticView, EntryKindView,
    LogDaySectionView, LogFileStatusView, LogRowsView, LogView, LogViewRequest, SearchTotalsView,
    TotalsView,
};

/// How many characters of a line a diagnostic shows.
const DIAGNOSTIC_TEXT_LIMIT: usize = 200;

/// Where a view comes from.
pub struct Source<'a> {
    pub log_path: &'a Path,
    pub log_file_status: LogFileStatus,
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
    DayView {
        date: date.to_string(),
        prev_date: (date - Days::new(1)).to_string(),
        next_date: (date + Days::new(1)).to_string(),
        is_today: date == today,
        log_path: source.log_path.display().to_string(),
        log_file_status: file_status_view(source.log_file_status),
        entries: entries.into_iter().map(entry_view).collect(),
        diagnostics: log.diagnostics.iter().map(diagnostic_view).collect(),
    }
}

/// Builds the selected view from complete, timed entries in the period.
pub fn build_log_view(
    log: &ParsedLog,
    anchor: NaiveDate,
    today: NaiveDate,
    settings: &Settings,
    language: Language,
    request: &LogViewRequest,
    source: Source,
) -> LogView {
    let period = Period::from(request.period);
    let detail = request.detail.map_or(settings.detail_level, Into::into);
    let vm = settings.virtual_midnight;
    let bounds = period.bounds(anchor);
    let window = bounds
        .window(vm)
        .expect("a log date has a representable period");
    let entries = timed_entries(&log.entries, window, vm);
    let days = count_days(&entries);
    let view = activity_view(
        entries,
        detail,
        &settings.log_order,
        &request.query,
        language,
    );
    let search_totals = view.matching_minutes.map(|matching_minutes| {
        if period == Period::Day {
            let week = timed_entries(&log.entries, Window::week(anchor, vm), vm);
            let week_days = count_days(&week).max(1);
            let week_view =
                activity_view(week, detail, &settings.log_order, &request.query, language);
            let week_minutes = week_view.matching_minutes.unwrap_or_default();
            SearchTotalsView {
                matching_minutes,
                week_minutes: Some(week_minutes),
                per_day_minutes: week_minutes / week_days,
            }
        } else {
            SearchTotalsView {
                matching_minutes,
                week_minutes: None,
                per_day_minutes: matching_minutes / days.max(1),
            }
        }
    });
    let rows = match view.rows {
        ActivityRows::Chronological(entries) => LogRowsView::Chronological {
            sections: day_sections(entries, vm, language),
        },
        ActivityRows::Aggregated(groups) => LogRowsView::Aggregated {
            groups: groups
                .into_iter()
                .map(|group| ActivityGroupView {
                    label: group.label,
                    kind: entry_kind_view(group.kind),
                    duration_minutes: group.duration.num_minutes(),
                })
                .collect(),
        },
        ActivityRows::Categories(groups) => LogRowsView::Aggregated {
            groups: groups
                .into_iter()
                .map(|group| ActivityGroupView {
                    label: language
                        .category_label(group.category.as_deref())
                        .to_owned(),
                    kind: EntryKindView::Work,
                    duration_minutes: group.duration.num_minutes(),
                })
                .collect(),
        },
    };
    LogView {
        anchor_date: anchor.to_string(),
        follows_today: anchor == today,
        previous_date: period
            .adjacent(anchor, Direction::Previous)
            .map(|date| date.to_string()),
        next_date: period
            .next_until(anchor, today)
            .map(|date| date.to_string()),
        period_label: match period {
            Period::Day => day_heading(anchor, language),
            Period::Week => format!("{} – {}", bounds.first, bounds.last),
            Period::Month => month_label(anchor, language),
        },
        detail: detail.into(),
        report_style: settings.report_style.into(),
        rows,
        totals: totals_view(view.totals, 1),
        per_day: (period != Period::Day && days > 0).then(|| totals_view(view.totals, days)),
        search_totals,
        log_path: source.log_path.display().to_string(),
        log_file_status: file_status_view(source.log_file_status),
        diagnostics: log.diagnostics.iter().map(diagnostic_view).collect(),
        archive_enabled: settings.archive,
        // Both need the archive folder, which the caller looks at.
        archive_due: None,
        archive_interrupted: None,
    }
}

fn count_days(entries: &[TimedEntry]) -> i64 {
    entries.iter().filter(|entry| entry.is_day_start).count() as i64
}

fn totals_view(totals: Totals, divisor: i64) -> TotalsView {
    TotalsView {
        work_minutes: totals.work_minutes() / divisor,
        slack_minutes: totals.slack_minutes() / divisor,
    }
}

fn day_sections(
    entries: Vec<TimedEntry>,
    vm: NaiveTime,
    language: Language,
) -> Vec<LogDaySectionView> {
    let mut sections = Vec::<LogDaySectionView>::new();
    let mut current = None;
    for entry in entries {
        let date = virtual_day(entry.end, vm);
        if current != Some(date) {
            sections.push(LogDaySectionView {
                date: date.to_string(),
                label: day_label(date, language),
                entries: Vec::new(),
            });
            current = Some(date);
        }
        sections
            .last_mut()
            .expect("a section for the current day")
            .entries
            .push(entry_view(entry));
    }
    sections
}

const MONTHS_DE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

fn month_label(date: NaiveDate, language: Language) -> String {
    match language {
        Language::En => date.format("%B %Y").to_string(),
        Language::De => format!("{} {}", MONTHS_DE[date.month0() as usize], date.year()),
    }
}

const DAYS_DE: [&str; 7] = [
    "Montag",
    "Dienstag",
    "Mittwoch",
    "Donnerstag",
    "Freitag",
    "Samstag",
    "Sonntag",
];

fn day_label(date: NaiveDate, language: Language) -> String {
    match language {
        Language::En => date.format("%A, %Y-%m-%d").to_string(),
        Language::De => format!(
            "{}, {date}",
            DAYS_DE[date.weekday().num_days_from_monday() as usize]
        ),
    }
}

fn day_heading(date: NaiveDate, language: Language) -> String {
    let week = date.iso_week().week();
    match language {
        Language::En => format!("{} · Week {week}", date.format("%A, %B %-d, %Y")),
        Language::De => format!(
            "{}, {}. {} {} · KW {week}",
            DAYS_DE[date.weekday().num_days_from_monday() as usize],
            date.day(),
            MONTHS_DE[date.month0() as usize],
            date.year(),
        ),
    }
}

fn file_status_view(status: LogFileStatus) -> LogFileStatusView {
    match status {
        LogFileStatus::Exists => LogFileStatusView::Exists,
        LogFileStatus::Missing => LogFileStatusView::Missing,
        LogFileStatus::FolderMissing => LogFileStatusView::FolderMissing,
    }
}

fn entry_kind_view(kind: EntryKind) -> EntryKindView {
    match kind {
        EntryKind::Work => EntryKindView::Work,
        EntryKind::Slack => EntryKindView::Slack,
        EntryKind::Ignored => EntryKindView::Ignored,
    }
}

fn entry_view(entry: TimedEntry) -> DayEntryView {
    DayEntryView {
        line: entry.line,
        time: format_hhmm(entry.end.time()),
        start_time: format_hhmm(entry.start.time()),
        duration_minutes: (!entry.is_day_start).then(|| entry.duration.num_minutes()),
        text: entry.text,
        kind: entry_kind_view(entry.kind),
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
            DiagnosticKind::NulCharacter => DiagnosticKindView::NulCharacter,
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
    use crate::dto::{DiagnosticKindView, DiagnosticView, EntryKindView};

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
    fn day_heading_uses_selected_date_language_and_iso_week() {
        for (anchor, language, expected, previous, next) in [
            (
                d(2026, 6, 3),
                Language::De,
                "Mittwoch, 3. Juni 2026 · KW 23",
                "2026-06-02",
                "2026-06-04",
            ),
            (
                d(2026, 6, 3),
                Language::En,
                "Wednesday, June 3, 2026 · Week 23",
                "2026-06-02",
                "2026-06-04",
            ),
            (
                d(2021, 1, 1),
                Language::En,
                "Friday, January 1, 2021 · Week 53",
                "2020-12-31",
                "2021-01-02",
            ),
            (
                d(2021, 1, 4),
                Language::De,
                "Montag, 4. Januar 2021 · KW 1",
                "2021-01-03",
                "2021-01-05",
            ),
        ] {
            let view = build_log_view(
                &parse_log(b""),
                anchor,
                d(2026, 12, 5),
                &Settings::default(),
                language,
                &LogViewRequest::default(),
                source(),
            );
            assert_eq!(view.period_label, expected);
            assert_eq!(view.previous_date.as_deref(), Some(previous));
            assert_eq!(view.next_date.as_deref(), Some(next));
            assert!(!view.follows_today);
        }
    }

    #[test]
    fn offers_no_next_date_beyond_today() {
        for period in [
            crate::dto::PeriodView::Day,
            crate::dto::PeriodView::Week,
            crate::dto::PeriodView::Month,
        ] {
            let view = build_log_view(
                &parse_log(b""),
                d(2026, 12, 9),
                d(2026, 12, 9),
                &Settings::default(),
                Language::En,
                &LogViewRequest {
                    period,
                    ..Default::default()
                },
                source(),
            );
            assert_eq!(view.next_date, None);
            assert!(view.previous_date.is_some());
            assert!(view.follows_today);
        }
    }

    #[test]
    fn intervals_survive_search_and_virtual_midnight() {
        let log = parse_log(b"2026-06-03 23:50: Begin\n2026-06-04 00:15: Sketch\n");
        let first = view_of("2026-06-03 23:50: Begin\n", d(2026, 6, 3));
        assert_eq!(first.entries[0].start_time, "23:50");
        assert_eq!(first.entries[0].time, "23:50");
        assert_eq!(first.entries[0].duration_minutes, None);
        for period in [
            crate::dto::PeriodView::Day,
            crate::dto::PeriodView::Week,
            crate::dto::PeriodView::Month,
        ] {
            let view = build_log_view(
                &log,
                d(2026, 6, 3),
                d(2026, 6, 4),
                &Settings::default(),
                Language::En,
                &LogViewRequest {
                    period,
                    query: "Sketch".into(),
                    ..Default::default()
                },
                source(),
            );
            let LogRowsView::Chronological { sections } = view.rows else {
                panic!("expected intervals")
            };
            assert_eq!(sections.len(), 1);
            assert_eq!(sections[0].entries.len(), 1);
            let entry = &sections[0].entries[0];
            assert_eq!(entry.start_time, "23:50");
            assert_eq!(entry.time, "00:15");
            assert_eq!(entry.duration_minutes, Some(25));
        }
    }

    #[test]
    fn month_view_labels_entries_with_their_virtual_day() {
        let log = parse_log(b"2026-11-30 23:00: arrived\n2026-12-01 01:30: Late review\n2026-12-01 02:00: tomorrow\n");
        let view = build_log_view(
            &log,
            d(2026, 11, 30),
            d(2026, 12, 1),
            &timelog_core::Settings::default(),
            Language::En,
            &crate::dto::LogViewRequest {
                period: crate::dto::PeriodView::Month,
                ..Default::default()
            },
            source(),
        );
        let LogRowsView::Chronological { sections } = view.rows else {
            panic!("expected chronological sections")
        };
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].date, "2026-11-30");
        assert_eq!(sections[0].entries[1].text, "Late review");
        assert_eq!(view.per_day.unwrap().work_minutes, 150);
    }

    #[test]
    fn names_the_day_its_neighbours_and_the_file() {
        let view = view_of(SAMPLE, d(2026, 11, 26));
        assert_eq!(view.date, "2026-11-26");
        assert_eq!(view.prev_date, "2026-11-25");
        assert_eq!(view.next_date, "2026-11-27");
        assert!(view.is_today);
        assert_eq!(view.log_path, "/logs/timelog.txt");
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
    fn tells_the_kinds_of_the_entries() {
        use EntryKindView::{Ignored, Slack, Work};

        let view = view_of(SAMPLE, d(2026, 11, 26));
        assert_eq!(
            view.entries.iter().map(|e| e.kind).collect::<Vec<_>>(),
            [Work, Work, Work, Slack, Ignored, Work]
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
    fn an_empty_day_has_no_entries() {
        let view = view_of(SAMPLE, d(2026, 11, 1));
        assert!(view.entries.is_empty());
    }

    #[test]
    fn reports_every_kind_of_diagnostic_for_any_day() {
        use DiagnosticKindView::{
            ByteOrderMark, InvalidLine, InvalidUtf8, NulCharacter, OutOfOrder,
        };

        let log = parse_log(
            b"\xEF\xBB\xBF2026-11-26 09:00: a\nnonsense\n2026-11-26 08:00: b\n# caf\xE9\n# a\0b\n",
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
                (5, NulCharacter),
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
