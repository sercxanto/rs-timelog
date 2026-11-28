//! The values of the footer of the main window.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta, Timelike};

use crate::parse::ParsedLog;
use crate::time::{Window, virtual_day};
use crate::timeline::{Totals, timed_entries, totals};

/// The settings the footer depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FooterSettings {
    /// Hours to work per day; 0 or less hides the time left.
    pub hours: f64,
    /// Hours to be at the office per day; 0 or less hides the office time.
    pub office_hours: f64,
    /// The virtual midnight.
    pub vm: NaiveTime,
}

/// What remains of the working time of today.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeLeft {
    /// Time still to work, and when the goal is reached if work continues.
    Left {
        left: TimeDelta,
        until: NaiveDateTime,
    },
    /// Time worked beyond the goal, and when the goal was reached.
    Overtime {
        overtime: TimeDelta,
        finished_at: NaiveDateTime,
    },
}

/// How today's office time compares with its goal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtOffice {
    Left {
        present: TimeDelta,
        left: TimeDelta,
    },
    Overtime {
        present: TimeDelta,
        overtime: TimeDelta,
    },
}

/// The values shown in the footer for one virtual day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Footer {
    /// Whether the day shown is the current virtual day.
    pub is_today: bool,
    pub day: Totals,
    pub week: Totals,
    /// Virtual days of the week with at least one entry.
    pub week_days: u32,
    /// The week divided by `week_days`, in whole minutes; `None` without days.
    pub per_day: Option<Totals>,
    /// Time since the last entry of today, never negative.
    pub since_last: Option<TimeDelta>,
    pub time_left: Option<TimeLeft>,
    pub at_office: Option<AtOffice>,
}

/// Computes the footer for `date`.
///
/// `now` is cut to whole minutes. `typed` is the text in the entry field: a
/// `**` in it makes the running time count as slack, not as work. The running
/// values (`since_last`, `time_left`, `at_office`) exist only for today.
pub fn footer(
    log: &ParsedLog,
    date: NaiveDate,
    now: NaiveDateTime,
    typed: &str,
    settings: FooterSettings,
) -> Footer {
    let vm = settings.vm;
    let now = now
        .with_second(0)
        .and_then(|t| t.with_nanosecond(0))
        .unwrap_or(now);
    let is_today = date == virtual_day(now, vm);

    let day_entries = timed_entries(&log.entries, Window::day(date, vm), vm);
    let day = totals(&day_entries);
    let week_entries = timed_entries(&log.entries, Window::week(date, vm), vm);
    let week = totals(&week_entries);
    let week_days = week_entries.iter().filter(|e| e.is_day_start).count() as u32;
    let per_day = (week_days > 0).then(|| Totals {
        work: per_day_part(week.work, week_days),
        slack: per_day_part(week.slack, week_days),
    });

    let mut footer = Footer {
        is_today,
        day,
        week,
        week_days,
        per_day,
        since_last: None,
        time_left: None,
        at_office: None,
    };
    if !is_today {
        return footer;
    }

    // The last entry counts whatever its kind, and may lie after `now`.
    footer.since_last = day_entries
        .last()
        .map(|last| (now - last.end).max(TimeDelta::zero()));
    let running = footer.since_last.unwrap_or_else(TimeDelta::zero);
    let running_work = if typed.contains("**") {
        TimeDelta::zero()
    } else {
        running
    };

    if settings.hours > 0.0 {
        let goal = goal(settings.hours);
        let rest = goal - (day.work + running_work);
        footer.time_left = if rest >= TimeDelta::zero() {
            now.checked_add_signed(rest)
                .map(|until| TimeLeft::Left { left: rest, until })
        } else {
            now.checked_add_signed(rest)
                .map(|finished_at| TimeLeft::Overtime {
                    overtime: -rest,
                    finished_at,
                })
        };
    }
    if settings.office_hours > 0.0 {
        let goal = goal(settings.office_hours);
        let present = day.work + day.slack + running;
        footer.at_office = Some(if present > goal {
            AtOffice::Overtime {
                present,
                overtime: present - goal,
            }
        } else {
            AtOffice::Left {
                present,
                left: goal - present,
            }
        });
    }
    footer
}

/// `hours` as a duration, to the microsecond.
fn goal(hours: f64) -> TimeDelta {
    TimeDelta::microseconds((hours * 3.6e9).round() as i64)
}

/// `total` divided by `days`, rounded down to whole minutes.
fn per_day_part(total: TimeDelta, days: u32) -> TimeDelta {
    TimeDelta::minutes(total.num_minutes().div_euclid(i64::from(days)))
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, NaiveDateTime, NaiveTime, TimeDelta};

    use super::*;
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

    fn min(minutes: i64) -> TimeDelta {
        TimeDelta::minutes(minutes)
    }

    fn totals(work: i64, slack: i64) -> Totals {
        Totals {
            work: min(work),
            slack: min(slack),
        }
    }

    fn settings() -> FooterSettings {
        FooterSettings {
            hours: 8.0,
            office_hours: 9.0,
            vm: hm(2, 0),
        }
    }

    /// The footer of `log` on the 26th at 11:25:40, with the given typed text.
    fn at_1125(log: &str, typed: &str, settings: FooterSettings) -> Footer {
        let now = d(2026, 11, 26).and_hms_opt(11, 25, 40).unwrap();
        footer(
            &parse_log(log.as_bytes()),
            d(2026, 11, 26),
            now,
            typed,
            settings,
        )
    }

    #[test]
    fn sums_up_day_and_week() {
        let f = at_1125(SAMPLE, "", settings());
        assert!(f.is_today);
        assert_eq!(f.day, totals(120, 20));
        assert_eq!(f.week, totals(630, 20));
        assert_eq!(f.week_days, 2);
        assert_eq!(f.per_day, Some(totals(315, 10)));
        assert_eq!(f.since_last, Some(min(25)));
        assert_eq!(
            f.time_left,
            Some(TimeLeft::Left {
                left: min(335),
                until: dt(2026, 11, 26, 17, 0)
            })
        );
        assert_eq!(
            f.at_office,
            Some(AtOffice::Left {
                present: min(165),
                left: min(375)
            })
        );
    }

    #[test]
    fn running_time_does_not_count_as_work_with_two_stars() {
        let f = at_1125(SAMPLE, "Kaffee **", settings());
        assert_eq!(
            f.time_left,
            Some(TimeLeft::Left {
                left: min(360),
                until: dt(2026, 11, 26, 17, 25)
            })
        );
        assert_eq!(
            f.at_office,
            Some(AtOffice::Left {
                present: min(165),
                left: min(375)
            })
        );
    }

    #[test]
    fn reports_overtime() {
        let f = at_1125(
            SAMPLE,
            "",
            FooterSettings {
                hours: 2.0,
                office_hours: 2.0,
                ..settings()
            },
        );
        assert_eq!(
            f.time_left,
            Some(TimeLeft::Overtime {
                overtime: min(25),
                finished_at: dt(2026, 11, 26, 11, 0)
            })
        );
        assert_eq!(
            f.at_office,
            Some(AtOffice::Overtime {
                present: min(165),
                overtime: min(45)
            })
        );
    }

    #[test]
    fn zero_goals_hide_their_lines() {
        let f = at_1125(
            SAMPLE,
            "",
            FooterSettings {
                hours: 0.0,
                office_hours: 0.0,
                ..settings()
            },
        );
        assert_eq!((f.time_left, f.at_office), (None, None));
    }

    #[test]
    fn another_day_has_no_running_values() {
        let now = d(2026, 11, 26).and_hms_opt(11, 25, 40).unwrap();
        let f = footer(
            &parse_log(SAMPLE.as_bytes()),
            d(2026, 11, 25),
            now,
            "",
            settings(),
        );
        assert!(!f.is_today);
        assert_eq!(f.day, totals(510, 0));
        assert_eq!((f.since_last, f.time_left, f.at_office), (None, None, None));
    }

    #[test]
    fn today_without_entries() {
        let now = dt(2026, 11, 27, 9, 0);
        let f = footer(
            &parse_log(SAMPLE.as_bytes()),
            d(2026, 11, 27),
            now,
            "",
            settings(),
        );
        assert!(f.is_today);
        assert_eq!(f.since_last, None);
        assert_eq!(
            f.time_left,
            Some(TimeLeft::Left {
                left: min(480),
                until: dt(2026, 11, 27, 17, 0)
            })
        );
        assert_eq!(
            f.at_office,
            Some(AtOffice::Left {
                present: min(0),
                left: min(540)
            })
        );
        assert_eq!(f.week_days, 2);
    }

    #[test]
    fn empty_week_has_no_average() {
        let f = at_1125("", "", settings());
        assert_eq!(f.per_day, None);
        assert_eq!(f.week_days, 0);
        assert_eq!(f.week, Totals::default());
    }

    #[test]
    fn running_time_is_never_negative() {
        let log = format!("{SAMPLE}2026-11-26 12:00: later\n");
        let f = at_1125(&log, "", settings());
        assert_eq!(f.since_last, Some(min(0)));
    }

    #[test]
    fn fractional_hours() {
        let f = at_1125(
            "",
            "",
            FooterSettings {
                hours: 7.5,
                ..settings()
            },
        );
        assert!(matches!(
            f.time_left,
            Some(TimeLeft::Left { left, .. }) if left == min(450)
        ));
    }

    #[test]
    fn today_follows_the_virtual_midnight() {
        let now = dt(2026, 11, 27, 1, 30);
        let f = footer(
            &parse_log(SAMPLE.as_bytes()),
            d(2026, 11, 26),
            now,
            "",
            settings(),
        );
        assert!(f.is_today);
    }
}
