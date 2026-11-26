//! The file access of rs-timelog against real files in temporary directories.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use tempfile::tempdir;
use timelog_core::{AppendError, DEFAULT_VIRTUAL_MIDNIGHT, parse_log, platform_line_ending};
use timelog_file::{AppendFileError, append_entry, create_log_file, read_log};

/// A time in November 2026.
fn dt(day: u32, hour: u32, minute: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 11, day)
        .unwrap()
        .and_hms_opt(hour, minute, 0)
        .unwrap()
}

/// Appends with the default virtual midnight, 02:00.
fn append(path: &Path, now: NaiveDateTime, text: &str) -> Result<(), AppendFileError> {
    append_entry(path, now, text, DEFAULT_VIRTUAL_MIDNIGHT)
}

#[test]
fn read_missing_file_is_empty() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("nope.txt");

    let log = read_log(&path).unwrap();

    assert!(log.entries.is_empty());
    assert_eq!(log, parse_log(b""));
    assert!(!path.exists(), "reading must not create the file");
}

#[test]
fn read_parses_the_file_contents() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    let contents: &[u8] = b"2026-11-26 08:30: arrived\nnot an entry\n2026-11-26 09:00: Mail";
    fs::write(&path, contents).unwrap();

    let log = read_log(&path).unwrap();

    assert_eq!(log.entries.len(), 2);
    assert_eq!(log, parse_log(contents));
    assert_eq!(fs::read(&path).unwrap(), contents);
}

#[test]
fn read_error_other_than_missing_is_reported() {
    // A directory exists but cannot be read as a file.
    let dir = tempdir().unwrap();

    assert!(read_log(dir.path()).is_err());
}

#[test]
fn append_creates_file_in_existing_directory() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");

    append(&path, dt(26, 8, 30), "arrived").unwrap();

    let expected = format!(
        "2026-11-26 08:30: arrived{}",
        platform_line_ending().as_str()
    );
    assert_eq!(fs::read(&path).unwrap(), expected.as_bytes());
}

#[test]
fn append_into_missing_directory_fails() {
    let dir = tempdir().unwrap();
    let missing = dir.path().join("missing");

    let result = append(&missing.join("t.txt"), dt(26, 8, 30), "arrived");

    match result {
        Err(AppendFileError::Io(error)) => assert_eq!(error.kind(), ErrorKind::NotFound),
        other => panic!("expected an I/O error, got {other:?}"),
    }
    assert!(!missing.exists());
}

#[test]
fn append_preserves_existing_bytes_exactly() {
    // A byte order mark, a byte that is not UTF-8 and a CRLF terminator.
    let original: &[u8] = b"\xEF\xBB\xBF2026-11-26 08:30: caf\xE9\r\n";
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    fs::write(&path, original).unwrap();

    append(&path, dt(26, 9, 0), "x").unwrap();

    let expected = [original, b"2026-11-26 09:00: x\r\n"].concat();
    assert_eq!(fs::read(&path).unwrap(), expected);
}

#[test]
fn append_writes_into_the_same_file() {
    // A second name for the file sees the entry only if the file itself grew
    // and was not replaced by a new one.
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    let other_name = dir.path().join("link.txt");
    fs::write(&path, b"2026-11-26 08:30: a\n").unwrap();
    fs::hard_link(&path, &other_name).unwrap();

    append(&path, dt(26, 9, 0), "b").unwrap();

    assert_eq!(
        fs::read(&other_name).unwrap(),
        b"2026-11-26 08:30: a\n2026-11-26 09:00: b\n"
    );
}

#[test]
fn append_uses_fresh_file_content() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    fs::write(&path, b"2026-11-26 08:30: a\n").unwrap();

    append(&path, dt(26, 9, 0), "b").unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        b"2026-11-26 08:30: a\n2026-11-26 09:00: b\n"
    );

    // Another program replaces the whole file, the way editors do: by renaming
    // a new file over it. Its only entry is on the previous day.
    let replacement = dir.path().join("replacement.txt");
    fs::write(&replacement, b"2026-11-25 17:00: other\n").unwrap();
    fs::rename(&replacement, &path).unwrap();

    append(&path, dt(26, 10, 0), "c").unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        b"2026-11-25 17:00: other\n\n2026-11-26 10:00: c\n"
    );
}

#[test]
fn append_passes_virtual_midnight_on() {
    // 01:30 on the 26th belongs to the 25th with a virtual midnight of 02:00,
    // but not with one of 01:00.
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    fs::write(&path, b"2026-11-25 23:00: a\n").unwrap();
    let one_o_clock = NaiveTime::from_hms_opt(1, 0, 0).unwrap();

    append_entry(&path, dt(26, 1, 30), "b", one_o_clock).unwrap();

    assert_eq!(
        fs::read(&path).unwrap(),
        b"2026-11-25 23:00: a\n\n2026-11-26 01:30: b\n"
    );
}

#[test]
fn line_break_leaves_file_untouched() {
    // Without a final newline and on another day, so that every kind of
    // terminator would be due before a valid entry.
    let original: &[u8] = b"\xEF\xBB\xBF2026-11-25 17:00: a";
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    fs::write(&path, original).unwrap();

    let result = append(&path, dt(26, 9, 0), "a\nb");

    assert!(
        matches!(
            result,
            Err(AppendFileError::Text(AppendError::ContainsLineBreak))
        ),
        "{result:?}"
    );
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn rejected_text_does_not_create_the_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");

    let result = append(&path, dt(26, 9, 0), "   ");

    assert!(
        matches!(result, Err(AppendFileError::Text(AppendError::EmptyText))),
        "{result:?}"
    );
    assert!(!path.exists());
}

#[test]
fn append_file_errors_describe_their_cause() {
    let text: Box<dyn std::error::Error> =
        Box::new(AppendFileError::Text(AppendError::ContainsLineBreak));
    assert_eq!(text.to_string(), "the entry text contains a line break");

    let io = AppendFileError::Io(std::io::Error::other("disk on fire"));
    assert_eq!(io.to_string(), "disk on fire");
}

#[test]
fn create_log_file_makes_directories_and_refuses_existing() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("a").join("b").join("timelog.txt");

    create_log_file(&path).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"");

    let error = create_log_file(&path).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AlreadyExists);

    // An existing log must survive the attempt.
    fs::write(&path, b"2026-11-26 08:30: a\n").unwrap();
    let error = create_log_file(&path).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&path).unwrap(), b"2026-11-26 08:30: a\n");
}
