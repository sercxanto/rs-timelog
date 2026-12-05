//! Report data and its localized plain-text rendering.

use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt::{self, Write};

use chrono::{Datelike, NaiveDate, NaiveTime, TimeDelta};

use crate::activity_view::{ActivityGroup, CategoryGroup, category_groups, group_titles};
use crate::entry::{Entry, EntryKind, split_category};
use crate::language::Language;
use crate::settings::ReportStyle;
use crate::time::{DateRange, Period, format_hhmm};
use crate::timeline::{TimedEntry, Totals, timed_entries, totals};

/// The virtual dates covered by a report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportRange {
    Period { period: Period, anchor: NaiveDate },
    Custom(DateRange),
}

/// The contents and suggested file name for preview and export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub text: String,
    pub suggested_file_name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportError {
    InvalidRange,
}

impl fmt::Display for ReportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Invalid report date range")
    }
}

impl std::error::Error for ReportError {}

/// Builds a report from entries sorted by timestamp, as returned by the parser.
pub fn render_report(
    entries: &[Entry],
    range: ReportRange,
    vm: NaiveTime,
    style: ReportStyle,
    name: &str,
    language: Language,
) -> Result<Report, ReportError> {
    let dates = match range {
        ReportRange::Period { period, anchor } => period.bounds(anchor),
        ReportRange::Custom(dates) => dates,
    };
    let window = dates.window(vm).ok_or(ReportError::InvalidRange)?;
    let entries = timed_entries(entries, window, vm);
    let daily = matches!(
        range,
        ReportRange::Period {
            period: Period::Day,
            ..
        }
    );
    let order = if daily && style == ReportStyle::Plain {
        "start-time"
    } else {
        "name"
    };
    let data = ReportData::new(&entries, order);
    Ok(render(&data, range, style, name, language))
}

type TimedLabel<'a> = (&'a str, TimeDelta);

struct ReportData<'a> {
    first: Option<&'a TimedEntry>,
    activities: Vec<ActivityGroup>,
    categories: Vec<CategoryGroup>,
    tags: BTreeMap<&'a str, TimeDelta>,
    totals: Totals,
}

impl<'a> ReportData<'a> {
    fn new(entries: &'a [TimedEntry], order: &str) -> Self {
        let mut tags = BTreeMap::<&str, TimeDelta>::new();
        for entry in entries
            .iter()
            .filter(|entry| entry.kind != EntryKind::Ignored)
        {
            // split_entry has already removed repeated tags.
            for tag in &entry.tags {
                *tags.entry(tag).or_default() += entry.duration;
            }
        }
        Self {
            first: entries.first(),
            activities: group_titles(entries, order),
            categories: category_groups(entries),
            tags,
            totals: totals(entries),
        }
    }

    fn work_by_category(&self) -> BTreeMap<(bool, Option<&str>), Vec<TimedLabel<'_>>> {
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for activity in self
            .activities
            .iter()
            .filter(|item| item.kind == EntryKind::Work)
        {
            let (category, task) = split_category(&activity.label);
            let key = (category.is_none(), category);
            groups
                .entry(key)
                .or_default()
                .push((task, activity.duration));
        }
        groups
    }
}

fn render(
    data: &ReportData<'_>,
    range: ReportRange,
    style: ReportStyle,
    name: &str,
    language: Language,
) -> Report {
    let (heading, subject_dates, file_stem) = match range {
        ReportRange::Period {
            period: Period::Day,
            anchor,
        } => (
            words(language, "Daily report", "Tagesbericht"),
            anchor.to_string(),
            format!("daily-report-{anchor}"),
        ),
        ReportRange::Period {
            period: Period::Week,
            anchor,
        } => {
            let week = anchor.iso_week();
            (
                words(language, "Weekly report", "Wochenbericht"),
                format!(
                    "{} {:02}, {}",
                    words(language, "week", "KW"),
                    week.week(),
                    week.year()
                ),
                format!("weekly-report-{:04}-W{:02}", week.year(), week.week()),
            )
        }
        ReportRange::Period {
            period: Period::Month,
            anchor,
        } => (
            words(language, "Monthly report", "Monatsbericht"),
            anchor.format("%Y/%m").to_string(),
            format!("monthly-report-{}", anchor.format("%Y-%m")),
        ),
        ReportRange::Custom(DateRange { first, last }) => (
            words(language, "Custom date range report", "Zeitraumbericht"),
            format!("{first} - {last}"),
            format!("custom-report-{first}-to-{last}"),
        ),
    };

    let mut text = String::from(heading);
    let name = name.trim();
    if !name.is_empty() {
        let name = name.replace("\r\n", " ").replace(['\r', '\n'], " ");
        write!(text, " {} {name}", words(language, "for", "für")).unwrap();
    }
    writeln!(text, " ({subject_dates})\n").unwrap();

    let period = match range {
        ReportRange::Period { period, .. } => Some(period),
        ReportRange::Custom(_) => None,
    };
    if let Some(first) = data.first {
        match style {
            ReportStyle::Plain => render_plain(&mut text, data, first, period, language),
            ReportStyle::Categorized => render_categorized(&mut text, data, period, language),
        }
        if !data.tags.is_empty() {
            text.push_str(words(
                language,
                "\nTime spent in each area:\n\n",
                "\nZeit je Bereich:\n\n",
            ));
            write_ranked(
                &mut text,
                data.tags.iter().map(|(&tag, &duration)| (tag, duration)),
            );
            text.push_str(words(language,
                "\nAn activity can have several tags, so tag totals may differ from the report totals.\n",
                "\nEine Tätigkeit kann mehrere Tags haben. Daher können die Summen für einzelne Tags von den Berichtssummen abweichen.\n",
            ));
        }
    } else {
        writeln!(
            text,
            "{}",
            match (language, period) {
                (Language::En, Some(Period::Day)) => "No work done today.",
                (Language::En, Some(Period::Week)) => "No work done this week.",
                (Language::En, Some(Period::Month)) => "No work done this month.",
                (Language::En, None) => "No work done in this date range.",
                (Language::De, Some(Period::Day)) => "Heute wurde nicht gearbeitet.",
                (Language::De, Some(Period::Week)) => "In dieser Woche wurde nicht gearbeitet.",
                (Language::De, Some(Period::Month)) => "In diesem Monat wurde nicht gearbeitet.",
                (Language::De, None) => "In diesem Zeitraum wurde nicht gearbeitet.",
            }
        )
        .unwrap();
    }

    Report {
        text,
        suggested_file_name: format!("{file_stem}.txt"),
    }
}

fn render_plain(
    text: &mut String,
    data: &ReportData<'_>,
    first: &TimedEntry,
    period: Option<Period>,
    language: Language,
) {
    let daily = period == Some(Period::Day);
    if daily {
        writeln!(
            text,
            "{} {} {}\n",
            first.title,
            words(language, "at", "um"),
            format_hhmm(first.end.time())
        )
        .unwrap();
    }

    for group in data
        .activities
        .iter()
        .filter(|group| group.kind == EntryKind::Work)
    {
        write_activity(text, &group.label, &long_duration(group.duration, language));
    }
    if data
        .activities
        .iter()
        .any(|group| group.kind == EntryKind::Work)
    {
        text.push('\n');
    }
    let work = long_duration(data.totals.work, language);
    writeln!(
        text,
        "{}: {work}",
        total_label(language, period, ReportStyle::Plain)
    )
    .unwrap();

    if !data.categories.is_empty() {
        text.push_str(words(
            language,
            "\nBy category:\n\n",
            "\nNach Kategorie:\n\n",
        ));
        let mut categories: Vec<_> = data.categories.iter().collect();
        categories.sort_by_key(|group| Language::En.category_label(group.category.as_deref()));
        for group in categories {
            write_activity(
                text,
                language.category_label(group.category.as_deref()),
                &long_duration(group.duration, language),
            );
        }
    }

    if daily {
        text.push_str(words(language, "\nSlacking:\n\n", "\nPausen:\n\n"));
        for group in data
            .activities
            .iter()
            .filter(|group| group.kind == EntryKind::Slack)
        {
            write_activity(text, &group.label, &long_duration(group.duration, language));
        }
        writeln!(
            text,
            "{}: {}",
            words(language, "Time spent slacking", "Pausenzeit"),
            long_duration(data.totals.slack, language)
        )
        .unwrap();
    }
}

fn render_categorized(
    text: &mut String,
    data: &ReportData<'_>,
    period: Option<Period>,
    language: Language,
) {
    for ((_, name), tasks) in data.work_by_category() {
        writeln!(text, "{}:", language.category_label(name)).unwrap();
        let mut subtotal = TimeDelta::zero();
        for (task, duration) in tasks {
            text.push_str("  ");
            write_activity(text, task, &short_duration(duration));
            subtotal += duration;
        }
        writeln!(
            text,
            "  {}  {}\n",
            words(language, "Subtotal", "Zwischensumme"),
            short_duration(subtotal)
        )
        .unwrap();
    }

    writeln!(
        text,
        "{}: {}",
        total_label(language, period, ReportStyle::Categorized),
        short_duration(data.totals.work)
    )
    .unwrap();
    if !data.categories.is_empty() {
        text.push_str(words(
            language,
            "\nCategories by time spent:\n\n",
            "\nKategorien nach Zeitaufwand:\n\n",
        ));
        let mut categories: Vec<_> = data.categories.iter().collect();
        categories.sort_by_key(|group| {
            (
                Reverse(group.duration),
                Language::En.category_label(group.category.as_deref()),
            )
        });
        write_rows(
            text,
            categories
                .into_iter()
                .map(|group| {
                    (
                        language.category_label(group.category.as_deref()),
                        group.duration,
                    )
                })
                .collect(),
        );
    }
}

fn write_activity(text: &mut String, label: &str, duration: &str) {
    writeln!(text, "{label:<40}  {duration}").unwrap();
}

fn write_ranked<'a>(text: &mut String, rows: impl Iterator<Item = TimedLabel<'a>>) {
    let mut rows: Vec<_> = rows.collect();
    rows.sort_by_key(|&(label, duration)| (Reverse(duration), label));
    write_rows(text, rows);
}

fn write_rows(text: &mut String, rows: Vec<TimedLabel<'_>>) {
    let width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0);
    for (label, duration) in rows {
        writeln!(text, "  {label:<width$}  {:>5}", short_duration(duration)).unwrap();
    }
}

fn total_label(language: Language, period: Option<Period>, style: ReportStyle) -> &'static str {
    match (language, period, style) {
        (Language::En, Some(Period::Day), ReportStyle::Plain) => "Total work done",
        (Language::En, Some(Period::Day), _) => "Total work done today",
        (Language::En, Some(Period::Week), _) => "Total work done this week",
        (Language::En, Some(Period::Month), _) => "Total work done this month",
        (Language::En, None, _) => "Total work done in this date range",
        (Language::De, Some(Period::Day), ReportStyle::Plain) => "Arbeitszeit insgesamt",
        (Language::De, Some(Period::Day), _) => "Arbeitszeit heute",
        (Language::De, Some(Period::Week), _) => "Arbeitszeit in dieser Woche",
        (Language::De, Some(Period::Month), _) => "Arbeitszeit in diesem Monat",
        (Language::De, None, _) => "Arbeitszeit in diesem Zeitraum",
    }
}

fn words(language: Language, en: &'static str, de: &'static str) -> &'static str {
    match language {
        Language::En => en,
        Language::De => de,
    }
}

fn short_duration(duration: TimeDelta) -> String {
    let minutes = duration.num_minutes();
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

fn long_duration(duration: TimeDelta, language: Language) -> String {
    let minutes = duration.num_minutes();
    let (hours, minutes) = (minutes / 60, minutes % 60);
    if hours == 0 {
        return format!("{minutes} min");
    }
    let unit = if hours == 1 {
        words(language, "hour", "Stunde")
    } else {
        words(language, "hours", "Stunden")
    };
    if minutes == 0 {
        format!("{hours} {unit}")
    } else {
        format!("{hours} {unit} {minutes} min")
    }
}

#[cfg(test)]
mod tests {
    use crate::parse::parse_log;
    use crate::time::DEFAULT_VIRTUAL_MIDNIGHT;

    use super::*;

    const SAMPLE: &str = "\
2021-01-01 08:00: Arrived
2021-01-01 08:30: Zeta: Draft -- review review team
2021-01-01 09:30: Alpha: Read
2021-01-01 09:45: Break ** -- review
2021-01-01 10:00: Ignore *** -- team excluded
2021-01-01 10:15: Mail
";

    fn date(value: &str) -> NaiveDate {
        value.parse().unwrap()
    }

    fn render(log: &str, range: ReportRange, style: ReportStyle, name: &str) -> Report {
        render_report(
            &parse_log(log.as_bytes()).entries,
            range,
            DEFAULT_VIRTUAL_MIDNIGHT,
            style,
            name,
            Language::En,
        )
        .unwrap()
    }

    fn lines(text: &str) -> Vec<String> {
        text.lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect()
    }

    #[test]
    fn custom_range_includes_the_last_virtual_night() {
        let first = date("2026-12-31");
        let last = date("2027-01-01");
        let log = "\
2027-01-01 23:30: Arrived
2027-01-02 01:30: Night task
2027-01-02 02:00: Next day starts
2027-01-02 03:00: Next task
";
        for first in [first, last] {
            let range = ReportRange::Custom(DateRange { first, last });
            let report = render(log, range, ReportStyle::Plain, "");
            assert!(lines(&report.text).contains(&"Night task 2 hours".into()));
            assert!(!report.text.contains("Next task"));
        }
        for (first, last) in [(last, first), (first, NaiveDate::MAX)] {
            let result = render_report(
                &[],
                ReportRange::Custom(DateRange { first, last }),
                DEFAULT_VIRTUAL_MIDNIGHT,
                ReportStyle::Plain,
                "",
                Language::En,
            );
            assert_eq!(result, Err(ReportError::InvalidRange));
        }
    }

    #[test]
    fn all_periods_support_both_styles() {
        let anchor = date("2021-01-01");
        for (range, heading, file_name) in [
            (
                ReportRange::Period {
                    period: Period::Day,
                    anchor,
                },
                "Daily report for Ada (2021-01-01)",
                "daily-report-2021-01-01.txt",
            ),
            (
                ReportRange::Period {
                    period: Period::Week,
                    anchor,
                },
                "Weekly report for Ada (week 53, 2020)",
                "weekly-report-2020-W53.txt",
            ),
            (
                ReportRange::Period {
                    period: Period::Month,
                    anchor,
                },
                "Monthly report for Ada (2021/01)",
                "monthly-report-2021-01.txt",
            ),
            (
                ReportRange::Custom(DateRange {
                    first: anchor,
                    last: date("2021-01-02"),
                }),
                "Custom date range report for Ada (2021-01-01 - 2021-01-02)",
                "custom-report-2021-01-01-to-2021-01-02.txt",
            ),
        ] {
            for style in [ReportStyle::Plain, ReportStyle::Categorized] {
                let report = render(SAMPLE, range, style, "Ada");
                assert_eq!(report.text.lines().next(), Some(heading));
                assert_eq!(report.suggested_file_name, file_name);
                assert!(report.text.ends_with('\n'));
                assert!(!report.text.contains("To:") && !report.text.contains("Subject:"));
                assert!(
                    !render(SAMPLE, range, style, "")
                        .text
                        .lines()
                        .next()
                        .unwrap()
                        .contains(" for ")
                );
                if style == ReportStyle::Plain {
                    assert!(report.text.contains("1 hour 45 min"));
                    assert!(lines(&report.text).contains(&"Alpha 1 hour".into()));
                } else {
                    assert!(report.text.contains("1:45"));
                    assert!(lines(&report.text).contains(&"Alpha 1:00".into()));
                }
            }
        }
    }

    #[test]
    fn german_reports_cover_all_ranges_and_styles() {
        let anchor = date("2021-01-01");
        for (range, heading, file_name) in [
            (
                ReportRange::Period {
                    period: Period::Day,
                    anchor,
                },
                "Tagesbericht für Äda (2021-01-01)",
                "daily-report-2021-01-01.txt",
            ),
            (
                ReportRange::Period {
                    period: Period::Week,
                    anchor,
                },
                "Wochenbericht für Äda (KW 53, 2020)",
                "weekly-report-2020-W53.txt",
            ),
            (
                ReportRange::Period {
                    period: Period::Month,
                    anchor,
                },
                "Monatsbericht für Äda (2021/01)",
                "monthly-report-2021-01.txt",
            ),
            (
                ReportRange::Custom(DateRange {
                    first: anchor,
                    last: date("2021-01-02"),
                }),
                "Zeitraumbericht für Äda (2021-01-01 - 2021-01-02)",
                "custom-report-2021-01-01-to-2021-01-02.txt",
            ),
        ] {
            let entries = parse_log(SAMPLE.as_bytes()).entries;
            for style in [ReportStyle::Plain, ReportStyle::Categorized] {
                let report = render_report(
                    &entries,
                    range,
                    DEFAULT_VIRTUAL_MIDNIGHT,
                    style,
                    "Äda",
                    Language::De,
                )
                .unwrap();
                assert_eq!(report.text.lines().next(), Some(heading));
                assert_eq!(report.suggested_file_name, file_name);
                assert!(report.text.ends_with('\n'));
                assert!(report.text.contains("Zeit je Bereich:"));
                if style == ReportStyle::Plain {
                    assert!(report.text.contains("1 Stunde 45 min"));
                    assert!(lines(&report.text).contains(&"Alpha 1 Stunde".into()));
                } else {
                    assert!(report.text.contains("1:45"));
                    assert!(lines(&report.text).contains(&"Alpha 1:00".into()));
                }
            }
        }
    }

    #[test]
    fn german_empty_and_slack_only_reports() {
        let range = ReportRange::Period {
            period: Period::Day,
            anchor: date("2021-01-01"),
        };
        let log = "2021-01-01 08:00: arrivé\n2021-01-01 08:10: kaffeepause ** -- coffee";
        for style in [ReportStyle::Plain, ReportStyle::Categorized] {
            let empty = render_report(
                &[],
                range,
                DEFAULT_VIRTUAL_MIDNIGHT,
                style,
                "",
                Language::De,
            )
            .unwrap();
            assert_eq!(
                empty.text,
                "Tagesbericht (2021-01-01)\n\nHeute wurde nicht gearbeitet.\n"
            );
            let report = render_report(
                &parse_log(log.as_bytes()).entries,
                range,
                DEFAULT_VIRTUAL_MIDNIGHT,
                style,
                "",
                Language::De,
            )
            .unwrap();
            assert!(report.text.contains("Arbeitszeit"));
            assert!(lines(&report.text).contains(&"coffee 0:10".into()));
            assert!(
                !report.text.contains("Nach Kategorie:")
                    && !report.text.contains("Kategorien nach Zeitaufwand:")
            );
            if style == ReportStyle::Plain {
                assert!(report.text.contains("arrivé um 08:00"));
                assert!(report.text.contains("Pausenzeit: 10 min"));
            }
        }
    }

    const CATEGORY_SAMPLE: &str = "2021-01-01 08:00: arrivé\n2021-01-01 10:00: No category: prüfen -- work\n2021-01-01 10:30: analyse";

    #[test]
    fn report_keeps_named_category_task_and_tag_text() {
        let range = ReportRange::Period {
            period: Period::Day,
            anchor: date("2021-01-01"),
        };
        let entries = parse_log(CATEGORY_SAMPLE.as_bytes()).entries;
        for (language, unnamed) in [
            (Language::En, "No category"),
            (Language::De, "Ohne Kategorie"),
        ] {
            for style in [ReportStyle::Plain, ReportStyle::Categorized] {
                let report = render_report(
                    &entries,
                    range,
                    DEFAULT_VIRTUAL_MIDNIGHT,
                    style,
                    "  ",
                    language,
                )
                .unwrap();
                let rows = lines(&report.text);
                assert!(report.text.contains("prüfen"));
                assert!(report.text.contains("analyse"));
                assert!(rows.contains(&"work 2:00".into()));
                let (named_duration, unnamed_duration) = match (style, language) {
                    (ReportStyle::Categorized, _) => ("2:00", "0:30"),
                    (_, Language::De) => ("2 Stunden", "30 min"),
                    (_, Language::En) => ("2 hours", "30 min"),
                };
                assert!(rows.contains(&format!("No category {named_duration}")));
                assert!(rows.contains(&format!("{unnamed} {unnamed_duration}")));
            }
        }
    }

    #[test]
    fn a_multiline_name_keeps_the_heading_on_one_line() {
        let range = ReportRange::Period {
            period: Period::Day,
            anchor: date("2021-01-01"),
        };
        let report = render("", range, ReportStyle::Plain, "Ada\r\nMüller");
        assert_eq!(
            report.text.lines().next(),
            Some("Daily report for Ada Müller (2021-01-01)")
        );
        assert!(!report.text.contains('\r'));
    }

    #[test]
    fn tags_include_slack_and_each_distinct_tag_on_work() {
        let range = ReportRange::Period {
            period: Period::Day,
            anchor: date("2021-01-01"),
        };
        for style in [ReportStyle::Plain, ReportStyle::Categorized] {
            let report = render(SAMPLE, range, style, "");
            let (_, tags) = report
                .text
                .split_once("Time spent in each area:\n")
                .unwrap();
            let rows = lines(tags);
            let rows: Vec<_> = rows
                .iter()
                .filter(|row| !row.is_empty())
                .take(2)
                .map(String::as_str)
                .collect();
            assert_eq!(rows, ["review 0:45", "team 0:30"]);
            assert!(!tags.contains("excluded"));
        }
    }

    #[test]
    fn daily_plain_lists_start_and_slack_and_orders_work_by_start() {
        let range = ReportRange::Period {
            period: Period::Day,
            anchor: date("2021-01-01"),
        };
        let report = render(SAMPLE, range, ReportStyle::Plain, "");
        assert!(report.text.contains("Arrived at 08:00"));
        assert!(
            report.text.find("Zeta: Draft").unwrap() < report.text.find("Alpha: Read").unwrap()
        );
        assert!(lines(&report.text).contains(&"Break ** 15 min".into()));
        assert!(report.text.contains("Time spent slacking: 15 min"));
    }

    #[test]
    fn categorized_sections_and_category_totals_use_their_own_order() {
        let range = ReportRange::Period {
            period: Period::Week,
            anchor: date("2021-01-01"),
        };
        let report = render(SAMPLE, range, ReportStyle::Categorized, "");
        let (sections, summary) = report.text.split_once("Categories by time spent:").unwrap();
        assert!(sections.find("Alpha:").unwrap() < sections.find("Zeta:").unwrap());
        assert!(sections.find("Zeta:").unwrap() < sections.find("No category:").unwrap());
        let rows = lines(summary);
        let rows: Vec<_> = rows
            .iter()
            .filter(|row| !row.is_empty())
            .take(3)
            .map(String::as_str)
            .collect();
        assert_eq!(rows, ["Alpha 1:00", "Zeta 0:30", "No category 0:15"]);
    }

    #[test]
    fn empty_and_slack_only_reports_render_in_both_styles() {
        let range = ReportRange::Period {
            period: Period::Day,
            anchor: date("2021-01-01"),
        };
        let slack_only = "2021-01-01 08:00: Arrived\n2021-01-01 08:10: Break ** -- coffee";
        for style in [ReportStyle::Plain, ReportStyle::Categorized] {
            let empty = render("", range, style, "");
            assert!(empty.text.contains("No work done today.\n"));
            let report = render(slack_only, range, style, "");
            assert!(report.text.contains("Total work done"));
            assert!(lines(&report.text).contains(&"coffee 0:10".into()));
            assert!(!report.text.contains("Categories by time spent:"));
        }
    }
}
