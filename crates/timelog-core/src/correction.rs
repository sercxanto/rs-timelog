//! Time corrections at the start of an entry text: `10:30 Text`, `-15 Text`
//! and `+N Text`.

use chrono::{Duration, NaiveDateTime, NaiveTime};

use crate::parse::ParsedLog;
use crate::time::{Window, virtual_day};

/// An entry text with the time correction taken off it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Corrected<'a> {
    /// The text of the entry: the rest after a valid correction, otherwise the
    /// whole text as it was typed.
    pub text: &'a str,
    /// When the activity ended: the corrected time, otherwise `now`.
    pub timestamp: NaiveDateTime,
}

/// What a correction prefix says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// `HH:MM`, a time of the virtual day of now.
    Absolute { hour: u32, minute: u32 },
    /// `-N`, N minutes before now.
    Minus(i64),
    /// `+N`, N minutes after the last entry of the virtual day of now.
    Plus(i64),
}

/// Recognizes a correction prefix at the start of `text`, which may be
/// preceded by whitespace. Returns its kind and its length in bytes, including
/// the whitespace after it. Purely syntactic apart from the ranges of the
/// relative minutes; hour and minute of an absolute time are not range-checked
/// here, and whether a time is acceptable is not checked at all.
fn parse_prefix(text: &str) -> Option<(Kind, usize)> {
    let body = text.trim_start();
    let leading = text.len() - body.len();
    let bytes = body.as_bytes();

    let (kind, marker_len) = if bytes.len() >= 5
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2] == b':'
        && bytes[3].is_ascii_digit()
        && bytes[4].is_ascii_digit()
    {
        let hour = u32::from(bytes[0] - b'0') * 10 + u32::from(bytes[1] - b'0');
        let minute = u32::from(bytes[3] - b'0') * 10 + u32::from(bytes[4] - b'0');
        (Kind::Absolute { hour, minute }, 5)
    } else if let Some(sign @ (b'+' | b'-')) = bytes.first().copied() {
        let digits = &bytes[1..];
        let count = digits.iter().take_while(|b| b.is_ascii_digit()).count();
        if count == 0 || count > 3 || digits[0] == b'0' {
            return None;
        }
        let minutes = digits[..count]
            .iter()
            .fold(0_i64, |acc, b| acc * 10 + i64::from(b - b'0'));
        if minutes > 199 {
            return None;
        }
        let kind = if sign == b'+' {
            Kind::Plus(minutes)
        } else {
            Kind::Minus(minutes)
        };
        (kind, 1 + count)
    } else {
        return None;
    };

    // The marker is ASCII, so `marker_len` is a character boundary.
    let after = &body[marker_len..];
    let rest = after.trim_start();
    if rest.len() == after.len() {
        return None;
    }
    Some((kind, leading + marker_len + (after.len() - rest.len())))
}

/// Splits a time correction off the start of `text`, without checking whether
/// the time is acceptable. Returns the prefix, whitespace included, and the
/// rest. If there is no prefix, the first part is empty.
pub fn split_correction_prefix(text: &str) -> (&str, &str) {
    match parse_prefix(text) {
        Some((_, len)) => text.split_at(len),
        None => ("", text),
    }
}

/// Applies a time correction at the start of `text`, if there is a valid one.
///
/// `text` must be trimmed and `now` must have no seconds. A correction is valid
/// if its time is neither after `now` nor before the latest entry of the whole
/// log; equality is allowed. `-N` counts back from `now`, `+N` forward from the
/// last entry of the virtual day of `now`, and `HH:MM` is a time on that day,
/// on the next calendar day if it lies before the virtual midnight `vm`. Where
/// there is no valid correction, the text is kept as it is and the timestamp is
/// `now`.
pub fn apply_correction<'a>(
    log: &ParsedLog,
    text: &'a str,
    now: NaiveDateTime,
    vm: NaiveTime,
) -> Corrected<'a> {
    let uncorrected = Corrected {
        text,
        timestamp: now,
    };
    let Some((kind, len)) = parse_prefix(text) else {
        return uncorrected;
    };
    let today = virtual_day(now, vm);
    let timestamp = match kind {
        Kind::Absolute { hour, minute } => NaiveTime::from_hms_opt(hour, minute, 0).and_then(|t| {
            let day = if t < vm { today.succ_opt()? } else { today };
            Some(day.and_time(t))
        }),
        Kind::Minus(minutes) => now.checked_sub_signed(Duration::minutes(minutes)),
        Kind::Plus(minutes) => {
            let window = Window::day(today, vm);
            log.entries
                .iter()
                .rev()
                .find(|entry| window.contains(entry.timestamp))
                .and_then(|entry| {
                    entry
                        .timestamp
                        .checked_add_signed(Duration::minutes(minutes))
                })
        }
    };
    let Some(timestamp) = timestamp else {
        return uncorrected;
    };
    let not_before_latest = log
        .last_entry()
        .is_none_or(|latest| timestamp >= latest.timestamp);
    if timestamp > now || !not_before_latest {
        return uncorrected;
    }
    Corrected {
        text: &text[len..],
        timestamp,
    }
}

#[cfg(test)]
mod tests {
    use chrono::{NaiveDate, NaiveDateTime};

    use super::*;
    use crate::parse::parse_log;
    use crate::time::DEFAULT_VIRTUAL_MIDNIGHT;

    const VM: chrono::NaiveTime = DEFAULT_VIRTUAL_MIDNIGHT; // 02:00
    const LOG: &[u8] = b"2026-11-26 08:30: arrived\n2026-11-26 09:15: Mail\n";

    fn dt(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 11, day)
            .unwrap()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
    }

    /// Applies a correction at 10:00 on the 26th.
    fn at_ten(log: &[u8], text: &str) -> (String, NaiveDateTime) {
        let corrected = apply_correction(&parse_log(log), text, dt(26, 10, 0), VM);
        (corrected.text.to_owned(), corrected.timestamp)
    }

    /// What no correction looks like at 10:00 on the 26th.
    fn unchanged(text: &str) -> (String, NaiveDateTime) {
        (text.to_owned(), dt(26, 10, 0))
    }

    #[test]
    fn absolute_time_sets_the_timestamp() {
        assert_eq!(
            at_ten(LOG, "09:30 Review"),
            ("Review".to_owned(), dt(26, 9, 30))
        );
    }

    #[test]
    fn absolute_time_may_equal_now_or_the_last_entry() {
        assert_eq!(at_ten(LOG, "10:00 a"), ("a".to_owned(), dt(26, 10, 0)));
        assert_eq!(at_ten(LOG, "09:15 a"), ("a".to_owned(), dt(26, 9, 15)));
    }

    #[test]
    fn absolute_time_in_the_future_or_before_the_last_entry_is_no_correction() {
        for text in ["10:01 a", "09:14 a"] {
            assert_eq!(at_ten(LOG, text), unchanged(text), "{text}");
        }
    }

    #[test]
    fn absolute_time_before_virtual_midnight_is_on_the_next_calendar_day() {
        let log = b"2026-11-26 23:50: x\n";
        let now = dt(27, 1, 40);
        let late = apply_correction(&parse_log(log), "01:30 late", now, VM);
        assert_eq!((late.text, late.timestamp), ("late", dt(27, 1, 30)));
        let evening = apply_correction(&parse_log(log), "23:55 x", now, VM);
        assert_eq!((evening.text, evening.timestamp), ("x", dt(26, 23, 55)));
    }

    #[test]
    fn absolute_time_needs_two_digits_each_and_whitespace() {
        for text in ["9:30 a", "09:30a", "09:30", "24:00 a", "09:60 a"] {
            assert_eq!(at_ten(LOG, text), unchanged(text), "{text}");
        }
    }

    #[test]
    fn minus_counts_back_from_now() {
        assert_eq!(at_ten(LOG, "-15 Mail"), ("Mail".to_owned(), dt(26, 9, 45)));
        assert_eq!(at_ten(LOG, "-45 x"), ("x".to_owned(), dt(26, 9, 15)));
        assert_eq!(at_ten(LOG, "-46 x"), unchanged("-46 x"));
    }

    #[test]
    fn plus_counts_on_from_the_last_entry_of_today() {
        assert_eq!(at_ten(LOG, "+10 x"), ("x".to_owned(), dt(26, 9, 25)));
        assert_eq!(at_ten(LOG, "+45 x"), ("x".to_owned(), dt(26, 10, 0)));
        assert_eq!(at_ten(LOG, "+46 x"), unchanged("+46 x"));
    }

    #[test]
    fn plus_without_an_entry_today_is_no_correction() {
        assert_eq!(at_ten(b"2026-11-25 17:00: a\n", "+5 x"), unchanged("+5 x"));
    }

    #[test]
    fn relative_minutes_go_from_1_to_199() {
        assert_eq!(at_ten(b"", "-1 x"), ("x".to_owned(), dt(26, 9, 59)));
        assert_eq!(at_ten(b"", "-199 x"), ("x".to_owned(), dt(26, 6, 41)));
        for text in ["-200 x", "-0 x", "-05 x", "-1999 x", "+5x"] {
            assert_eq!(at_ten(b"", text), unchanged(text), "{text}");
        }
    }

    #[test]
    fn any_whitespace_separates_and_is_removed() {
        assert_eq!(
            at_ten(LOG, "09:30\t  Review"),
            ("Review".to_owned(), dt(26, 9, 30))
        );
        assert_eq!(
            at_ten(LOG, "-15\u{a0}Mail"),
            ("Mail".to_owned(), dt(26, 9, 45))
        );
    }

    #[test]
    fn a_future_entry_makes_every_correction_invalid() {
        let log = b"2026-11-26 12:00: later\n";
        for text in ["09:30 a", "-5 a", "+5 a"] {
            assert_eq!(at_ten(log, text), unchanged(text), "{text}");
        }
    }

    #[test]
    fn splits_off_the_prefix() {
        for (text, expected) in [
            ("-15 rev", ("-15 ", "rev")),
            ("10:30  Mail", ("10:30  ", "Mail")),
            ("  +5 x", ("  +5 ", "x")),
            ("rev", ("", "rev")),
            ("+200 x", ("", "+200 x")),
            ("99:99 x", ("99:99 ", "x")),
        ] {
            assert_eq!(split_correction_prefix(text), expected, "{text:?}");
        }
    }
}
