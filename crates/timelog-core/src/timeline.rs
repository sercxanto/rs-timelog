//! Durations of entries and the totals over them.

use chrono::{NaiveDateTime, NaiveTime, TimeDelta};

use crate::entry::{Entry, EntryKind, SplitEntry, classify, split_entry};
use crate::time::{Window, virtual_day};

/// An entry together with the span of time it stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedEntry {
    /// Line number in the file, starting at 1.
    pub line: usize,
    /// Timestamp of the previous entry; equal to `end` for a day start.
    pub start: NaiveDateTime,
    /// Timestamp of the entry itself.
    pub end: NaiveDateTime,
    pub duration: TimeDelta,
    /// Whether no earlier entry of the same virtual day is in the window.
    pub is_day_start: bool,
    /// The whole text of the entry, tags included.
    pub text: String,
    pub title: String,
    pub tags: Vec<String>,
    pub kind: EntryKind,
}

/// Time summed up by kind of entry. Ignored entries are in neither sum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub work: TimeDelta,
    pub slack: TimeDelta,
}

impl Totals {
    /// The time worked, in whole minutes.
    pub fn work_minutes(&self) -> i64 {
        self.work.num_minutes()
    }

    /// The time off work, in whole minutes.
    pub fn slack_minutes(&self) -> i64 {
        self.slack.num_minutes()
    }
}

/// The entries within `window`, each timed from the one before it.
///
/// The first entry of each virtual day starts a day and lasts no time. Only
/// entries within the window count as predecessors, whatever their kind.
///
/// `entries` must be sorted by timestamp, as those of a
/// [`ParsedLog`](crate::parse::ParsedLog) are.
pub fn timed_entries(entries: &[Entry], window: Window, vm: NaiveTime) -> Vec<TimedEntry> {
    let mut timed = Vec::new();
    let mut previous: Option<NaiveDateTime> = None;
    for entry in entries.iter().filter(|e| window.contains(e.timestamp)) {
        let end = entry.timestamp;
        let same_day = previous.filter(|&p| virtual_day(p, vm) == virtual_day(end, vm));
        let start = same_day.unwrap_or(end);
        let SplitEntry { title, tags } = split_entry(&entry.text);
        timed.push(TimedEntry {
            line: entry.line,
            start,
            end,
            duration: end - start,
            is_day_start: same_day.is_none(),
            text: entry.text.clone(),
            kind: classify(&title),
            title,
            tags,
        });
        previous = Some(end);
    }
    timed
}

/// Sums up the durations of the work and slack entries.
pub fn totals(entries: &[TimedEntry]) -> Totals {
    let mut totals = Totals::default();
    for entry in entries {
        match entry.kind {
            EntryKind::Work => totals.work += entry.duration,
            EntryKind::Slack => totals.slack += entry.duration,
            EntryKind::Ignored => {}
        }
    }
    totals
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::entry::EntryKind::{Ignored, Slack, Work};
    use crate::parse::parse_log;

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

    fn hm(hour: u32, minute: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(hour, minute, 0).unwrap()
    }

    fn dt(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        d(year, month, day).and_time(hm(hour, minute))
    }

    #[test]
    fn durations_follow_previous_entry_of_same_virtual_day() {
        let log = parse_log(SAMPLE.as_bytes());
        let day = timed_entries(
            &log.entries,
            Window::day(d(2026, 11, 26), hm(2, 0)),
            hm(2, 0),
        );
        assert_eq!(
            day.iter()
                .map(|e| e.duration.num_minutes())
                .collect::<Vec<_>>(),
            vec![0, 45, 45, 20, 10, 30]
        );
        assert_eq!(
            day.iter().map(|e| e.kind).collect::<Vec<_>>(),
            vec![Work, Work, Work, Slack, Ignored, Work]
        );
        assert!(day[0].is_day_start && !day[1].is_day_start);
        // An ignored (***) entry still is the starting point of the next one.
        assert_eq!(day[5].start, dt(2026, 11, 26, 10, 30));
    }

    #[test]
    fn totals_exclude_ignored_and_split_slack() {
        let log = parse_log(SAMPLE.as_bytes());
        let vm = hm(2, 0);
        let t = |w| totals(&timed_entries(&log.entries, w, vm));
        let day = t(Window::day(d(2026, 11, 26), vm));
        assert_eq!((day.work_minutes(), day.slack_minutes()), (120, 20));
        // 01:30 still counts towards the 25th.
        assert_eq!(t(Window::day(d(2026, 11, 25), vm)).work_minutes(), 510);
        let week = t(Window::week(d(2026, 11, 26), vm));
        assert_eq!((week.work_minutes(), week.slack_minutes()), (630, 20));
    }

    #[test]
    fn virtual_midnight_changes_day_assignment() {
        let log = parse_log(SAMPLE.as_bytes());
        let vm = hm(0, 0);
        let day = totals(&timed_entries(
            &log.entries,
            Window::day(d(2026, 11, 26), vm),
            vm,
        ));
        assert_eq!((day.work_minutes(), day.slack_minutes()), (540, 20));
    }

    #[test]
    fn carries_line_text_and_split_parts_of_each_entry() {
        let log =
            parse_log(b"# day\n2026-11-26 08:00: arrived\n2026-11-26 08:20: Mittag -- ** essen\n");
        let vm = hm(2, 0);
        let day = timed_entries(&log.entries, Window::day(d(2026, 11, 26), vm), vm);
        assert_eq!(
            day[1],
            TimedEntry {
                line: 3,
                start: dt(2026, 11, 26, 8, 0),
                end: dt(2026, 11, 26, 8, 20),
                duration: TimeDelta::minutes(20),
                is_day_start: false,
                text: "Mittag -- ** essen".into(),
                title: "Mittag **".into(),
                tags: vec!["essen".into()],
                kind: Slack,
            }
        );
        let first = dt(2026, 11, 26, 8, 0);
        assert_eq!((day[0].start, day[0].end), (first, first));
    }

    #[test]
    fn markers_inside_other_tags_do_not_affect_the_kind() {
        let log = parse_log(b"2026-11-26 08:00: a\n2026-11-26 09:00: b -- x** y***\n");
        let vm = hm(2, 0);
        let day = timed_entries(&log.entries, Window::day(d(2026, 11, 26), vm), vm);
        assert_eq!(day[1].kind, Work);
    }

    #[test]
    fn previous_entry_must_lie_within_the_window() {
        let log = parse_log(SAMPLE.as_bytes());
        let window = Window {
            start: dt(2026, 11, 26, 9, 0),
            end: dt(2026, 11, 26, 10, 20),
        };
        let part = timed_entries(&log.entries, window, hm(2, 0));
        assert_eq!(
            part.iter()
                .map(|e| (e.line, e.duration.num_minutes(), e.is_day_start))
                .collect::<Vec<_>>(),
            vec![(4, 0, true), (5, 45, false)]
        );
    }

    #[test]
    fn every_virtual_day_of_a_window_starts_anew() {
        let log = parse_log(SAMPLE.as_bytes());
        let vm = hm(2, 0);
        let week = timed_entries(&log.entries, Window::week(d(2026, 11, 26), vm), vm);
        assert_eq!(
            week.iter()
                .filter(|e| e.is_day_start)
                .map(|e| (e.line, e.start == e.end, e.duration.num_minutes()))
                .collect::<Vec<_>>(),
            vec![(1, true, 0), (3, true, 0)]
        );
    }

    #[test]
    fn totals_of_nothing_are_zero() {
        assert_eq!(totals(&[]), Totals::default());
        assert_eq!(Totals::default().work_minutes(), 0);
    }
}
