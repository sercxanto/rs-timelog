//! Time arithmetic: timestamps, virtual midnight and reporting windows.

use std::ops::Range;

use chrono::{Datelike, Days, Months, NaiveDate, NaiveDateTime, NaiveTime};

/// Time of day at which a new day starts unless configured otherwise (02:00).
pub const DEFAULT_VIRTUAL_MIDNIGHT: NaiveTime = NaiveTime::from_hms_opt(2, 0, 0).unwrap();

const TIMESTAMP_FORMAT: &str = "%Y-%m-%d %H:%M";
const HHMM_FORMAT: &str = "%H:%M";

/// Parses a log file timestamp of the form `YYYY-MM-DD HH:MM`.
///
/// Like gtimelog, the string must be exactly 16 characters long with the
/// separators in fixed positions, and each field is read the way Python's
/// `int()` reads it: surrounding whitespace and a sign are allowed. Years
/// below 1 are rejected because Python's `datetime` cannot represent them.
pub fn parse_timestamp(s: &str) -> Option<NaiveDateTime> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() != 16
        || chars[4] != '-'
        || chars[7] != '-'
        || chars[10] != ' '
        || chars[13] != ':'
    {
        return None;
    }
    let field = |range: Range<usize>| python_int(&chars[range]);
    let unsigned = |range: Range<usize>| u32::try_from(field(range)?).ok();

    // chrono accepts year 0 and negative years, gtimelog does not (MINYEAR = 1).
    let year = field(0..4).filter(|&year| year >= 1)?;
    NaiveDate::from_ymd_opt(year, unsigned(5..7)?, unsigned(8..10)?)?.and_hms_opt(
        unsigned(11..13)?,
        unsigned(14..16)?,
        0,
    )
}

/// Formats a timestamp as `YYYY-MM-DD HH:MM`.
pub fn format_timestamp(ts: NaiveDateTime) -> String {
    ts.format(TIMESTAMP_FORMAT).to_string()
}

/// Parses a time of day written as digits, a colon and digits, e.g. `2:00`.
pub fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    let (hour, minute) = s.split_once(':')?;
    NaiveTime::from_hms_opt(ascii_number(hour)?, ascii_number(minute)?, 0)
}

/// Formats a time of day as `HH:MM`.
pub fn format_hhmm(t: NaiveTime) -> String {
    t.format(HHMM_FORMAT).to_string()
}

/// The day a timestamp is counted towards: everything before the virtual
/// midnight `vm` still belongs to the previous day.
pub fn virtual_day(ts: NaiveDateTime, vm: NaiveTime) -> NaiveDate {
    if ts.time() < vm {
        ts.date() - Days::new(1)
    } else {
        ts.date()
    }
}

/// The calendar period shown around a virtual day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Day,
    Week,
    Month,
}

/// The direction of a navigation step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Previous,
    Next,
}

/// Inclusive virtual dates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateRange {
    pub first: NaiveDate,
    pub last: NaiveDate,
}

impl DateRange {
    /// Includes the full last virtual day, including its hours after calendar midnight.
    pub fn window(self, vm: NaiveTime) -> Option<Window> {
        if self.first > self.last {
            return None;
        }
        Some(Window::between(self.first, self.last.succ_opt()?, vm))
    }
}

impl Period {
    pub fn bounds(self, anchor: NaiveDate) -> DateRange {
        match self {
            Self::Day => DateRange {
                first: anchor,
                last: anchor,
            },
            Self::Week => {
                let offset = Days::new(anchor.weekday().num_days_from_monday().into());
                let first = anchor.checked_sub_days(offset).unwrap_or(NaiveDate::MIN);
                DateRange {
                    first,
                    last: anchor
                        .checked_add_days(Days::new(
                            6 - anchor.weekday().num_days_from_monday() as u64,
                        ))
                        .unwrap_or(NaiveDate::MAX),
                }
            }
            Self::Month => {
                let first = anchor.with_day(1).unwrap_or(NaiveDate::MIN);
                let last = first
                    .checked_add_months(Months::new(1))
                    .and_then(|next| next.pred_opt())
                    .unwrap_or(NaiveDate::MAX);
                DateRange { first, last }
            }
        }
    }

    /// Moves to an adjacent period using a date the log format can represent.
    pub fn adjacent(self, anchor: NaiveDate, direction: Direction) -> Option<NaiveDate> {
        let date = match (self, direction) {
            (Self::Day, Direction::Previous) => anchor.pred_opt(),
            (Self::Day, Direction::Next) => anchor.succ_opt(),
            (Self::Week, Direction::Previous) => anchor.checked_sub_days(Days::new(7)),
            (Self::Week, Direction::Next) => anchor.checked_add_days(Days::new(7)),
            (Self::Month, Direction::Previous) => {
                anchor.with_day(1)?.checked_sub_months(Months::new(1))
            }
            (Self::Month, Direction::Next) => {
                anchor.with_day(1)?.checked_add_months(Months::new(1))
            }
        }?;
        (1..=9999).contains(&date.year()).then_some(date)
    }

    /// The anchor one period ahead, or `None` if that period starts after
    /// `today` or lies outside the supported years. Never later than `today`,
    /// so a week or month that has begun is not left for the future.
    pub fn next_until(self, anchor: NaiveDate, today: NaiveDate) -> Option<NaiveDate> {
        let next = self.adjacent(anchor, Direction::Next)?;
        (self.bounds(next).first <= today).then(|| next.min(today))
    }
}

/// A half-open time span `[start, end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
}

impl Window {
    /// The virtual day `date`.
    pub fn day(date: NaiveDate, vm: NaiveTime) -> Self {
        Period::Day
            .bounds(date)
            .window(vm)
            .expect("representable day")
    }

    /// The week containing `date`, starting on Monday.
    pub fn week(date: NaiveDate, vm: NaiveTime) -> Self {
        Period::Week
            .bounds(date)
            .window(vm)
            .expect("representable week")
    }

    /// The calendar month containing `date`.
    pub fn month(date: NaiveDate, vm: NaiveTime) -> Self {
        Period::Month
            .bounds(date)
            .window(vm)
            .expect("representable month")
    }

    /// Whether `ts` lies within the window; `end` itself is outside.
    pub fn contains(&self, ts: NaiveDateTime) -> bool {
        (self.start..self.end).contains(&ts)
    }

    /// From the virtual midnight starting day `first` to the one starting day `end`.
    fn between(first: NaiveDate, end: NaiveDate, vm: NaiveTime) -> Self {
        Self {
            start: first.and_time(vm),
            end: end.and_time(vm),
        }
    }
}

/// Reads a timestamp field like Python's `int()`, restricted to ASCII digits:
/// surrounding whitespace and one sign are allowed, then only digits.
fn python_int(field: &[char]) -> Option<i32> {
    let text: String = field.iter().collect();
    let text = text.trim();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let magnitude = i32::try_from(ascii_number(digits)?).ok()?;
    Some(if text.starts_with('-') {
        -magnitude
    } else {
        magnitude
    })
}

/// Parses a non-empty run of ASCII digits.
fn ascii_number(digits: &str) -> Option<u32> {
    // `u32::from_str` alone would also accept a leading `+`.
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn parses_valid_timestamp() {
        assert_eq!(
            parse_timestamp("2026-11-26 08:30"),
            Some(dt(2026, 11, 26, 8, 30))
        );
    }

    #[test]
    fn rejects_wrong_shape() {
        for s in [
            "2026-11-26 8:30",
            "2026-11-26 08:30:00",
            "2026/11/26 08:30",
            "2026-11-26T08:30",
            "",
        ] {
            assert_eq!(parse_timestamp(s), None, "{s:?}");
        }
    }

    #[test]
    fn rejects_out_of_range() {
        for s in [
            "2026-13-01 08:00",
            "2026-02-30 08:00",
            "2026-11-26 24:00",
            "2026-11-26 08:60",
        ] {
            assert_eq!(parse_timestamp(s), None, "{s:?}");
        }
    }

    #[test]
    fn accepts_python_int_quirks_in_fields() {
        // gtimelog converts every field with Python's int(): whitespace and a sign are allowed.
        assert_eq!(
            parse_timestamp("2026- 1-05 09:05"),
            Some(dt(2026, 1, 5, 9, 5))
        );
        assert_eq!(
            parse_timestamp("2026-+1-05 09:05"),
            Some(dt(2026, 1, 5, 9, 5))
        );
        // "-0" is zero for int(), which is a valid hour and minute.
        assert_eq!(
            parse_timestamp("2026-01-05 -0:-0"),
            Some(dt(2026, 1, 5, 0, 0))
        );
    }

    #[test]
    fn counts_characters_not_bytes() {
        // A no-break space is two bytes in UTF-8 but one character, and int() strips it.
        assert_eq!(
            parse_timestamp("2026-\u{a0}1-05 09:05"),
            Some(dt(2026, 1, 5, 9, 5))
        );
        // 16 characters but 18 bytes: the shape is right, the letters are not digits.
        assert_eq!(parse_timestamp("2026-ää-05 09:05"), None);
        // 15 characters but 16 bytes: rejected for the length, not taken for a 16-byte string.
        assert_eq!(parse_timestamp("2026-ä-05 09:05"), None);
    }

    #[test]
    fn rejects_malformed_numbers() {
        for s in [
            "2026-+--05 09:05",
            "2026-+ -05 09:05",
            "2026-  -05 09:05",
            "2026--1-05 09:05",
            "2026-11-26 -1:00",
            "2026-11-26 0x:00",
        ] {
            assert_eq!(parse_timestamp(s), None, "{s:?}");
        }
    }

    #[test]
    fn rejects_years_below_one() {
        // Python's datetime has MINYEAR = 1, chrono would accept these.
        for s in ["0000-11-26 08:30", "-001-11-26 08:30", "  -0-11-26 08:30"] {
            assert_eq!(parse_timestamp(s), None, "{s:?}");
        }
        assert_eq!(parse_timestamp("0001-01-01 00:00"), Some(dt(1, 1, 1, 0, 0)));
    }

    #[test]
    fn formats_timestamp_zero_padded() {
        assert_eq!(format_timestamp(dt(2026, 1, 5, 9, 5)), "2026-01-05 09:05");
        assert_eq!(format_timestamp(dt(1, 1, 1, 0, 0)), "0001-01-01 00:00");
    }

    #[test]
    fn default_virtual_midnight_is_two_o_clock() {
        assert_eq!(DEFAULT_VIRTUAL_MIDNIGHT, hm(2, 0));
    }

    #[test]
    fn virtual_day_switches_exactly_at_virtual_midnight() {
        assert_eq!(
            virtual_day(dt(2026, 11, 26, 1, 59), hm(2, 0)),
            d(2026, 11, 25)
        );
        assert_eq!(
            virtual_day(dt(2026, 11, 26, 2, 0), hm(2, 0)),
            d(2026, 11, 26)
        );
        assert_eq!(
            virtual_day(dt(2026, 11, 26, 0, 0), hm(0, 0)),
            d(2026, 11, 26)
        );
    }

    #[test]
    fn windows_start_at_virtual_midnight() {
        let vm = hm(2, 0);
        assert_eq!(
            Window::day(d(2026, 11, 26), vm),
            Window {
                start: dt(2026, 11, 26, 2, 0),
                end: dt(2026, 11, 27, 2, 0)
            }
        );
        // Thursday -> week starts on Monday.
        assert_eq!(
            Window::week(d(2026, 11, 26), vm),
            Window {
                start: dt(2026, 11, 23, 2, 0),
                end: dt(2026, 11, 30, 2, 0)
            }
        );
        assert_eq!(
            Window::month(d(2026, 12, 15), vm),
            Window {
                start: dt(2026, 12, 1, 2, 0),
                end: dt(2027, 1, 1, 2, 0)
            }
        );
        let w = Window::day(d(2026, 11, 26), vm);
        assert!(w.contains(dt(2026, 11, 26, 2, 0)) && !w.contains(dt(2026, 11, 27, 2, 0)));
        assert!(!w.contains(dt(2026, 11, 26, 1, 59)) && w.contains(dt(2026, 11, 27, 1, 59)));
    }

    #[test]
    fn week_crossing_new_year_uses_virtual_midnight() {
        let range = Period::Week.bounds(d(2026, 1, 1));
        assert_eq!(
            range,
            DateRange {
                first: d(2025, 12, 29),
                last: d(2026, 1, 4)
            }
        );
        let window = range.window(hm(2, 0)).unwrap();
        assert!(window.contains(dt(2026, 1, 5, 1, 59)));
        assert!(!window.contains(dt(2026, 1, 5, 2, 0)));
    }

    #[test]
    fn next_until_stops_at_today() {
        let today = d(2026, 12, 9); // Wednesday
        assert_eq!(Period::Day.next_until(d(2026, 12, 8), today), Some(today));
        assert_eq!(Period::Day.next_until(today, today), None);
        assert_eq!(Period::Day.next_until(d(2026, 12, 10), today), None);
        // The next week has begun, but a week ahead lies in the future.
        assert_eq!(Period::Week.next_until(d(2026, 12, 4), today), Some(today));
        assert_eq!(
            Period::Week.next_until(d(2026, 11, 30), today),
            Some(d(2026, 12, 7))
        );
        assert_eq!(Period::Week.next_until(today, today), None);
        assert_eq!(
            Period::Month.next_until(d(2026, 11, 20), today),
            Some(d(2026, 12, 1))
        );
        assert_eq!(Period::Month.next_until(d(2026, 12, 1), today), None);
        assert_eq!(
            Period::Day.next_until(d(9999, 12, 31), d(9999, 12, 31)),
            None
        );
    }

    #[test]
    fn month_navigation_starts_at_first_day() {
        let february = Period::Month
            .adjacent(d(2024, 3, 31), Direction::Previous)
            .unwrap();
        assert_eq!(february, d(2024, 2, 1));
        assert_eq!(Period::Month.bounds(february).last, d(2024, 2, 29));
    }

    #[test]
    fn a_reversed_range_has_no_window() {
        assert_eq!(
            DateRange {
                first: d(2026, 1, 2),
                last: d(2026, 1, 1)
            }
            .window(hm(2, 0)),
            None
        );
    }

    #[test]
    fn navigation_stops_at_the_supported_years() {
        for period in [Period::Day, Period::Week, Period::Month] {
            assert_eq!(period.adjacent(d(1, 1, 1), Direction::Previous), None);
            assert_eq!(period.adjacent(d(9999, 12, 31), Direction::Next), None);
            assert!(
                period
                    .bounds(d(9999, 12, 31))
                    .window(hm(2, 0))
                    .unwrap()
                    .contains(dt(9999, 12, 31, 23, 59))
            );
        }
    }

    #[test]
    fn week_runs_from_monday_to_sunday() {
        let vm = hm(2, 0);
        let week = Window::week(d(2026, 11, 23), vm); // Monday
        assert_eq!(week.start, dt(2026, 11, 23, 2, 0));
        assert_eq!(Window::week(d(2026, 11, 29), vm), week); // Sunday
    }

    #[test]
    fn parses_hhmm_like_gtimelog() {
        assert_eq!(parse_hhmm("02:00"), Some(hm(2, 0)));
        assert_eq!(parse_hhmm("2:5"), Some(hm(2, 5)));
        assert_eq!(parse_hhmm("0000000002:005"), Some(hm(2, 5)));
        for s in [
            "24:00",
            "02:60",
            "ab",
            "02:00:00",
            "",
            ":00",
            "02:",
            "+2:00",
            " 2:00",
            "99999999999:00",
        ] {
            assert_eq!(parse_hhmm(s), None, "{s:?}");
        }
        assert_eq!(format_hhmm(hm(2, 5)), "02:05");
    }
}
