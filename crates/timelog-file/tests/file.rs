//! The file access of rs-timelog against real files in temporary directories.

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use tempfile::tempdir;
use timelog_core::{AppendError, DEFAULT_VIRTUAL_MIDNIGHT, parse_log, platform_line_ending};
use timelog_file::{
    AppendFileError, LogFileStatus, WriteOutcome, append_entry, create_log_file, is_unrelated_log,
    log_file_status, read_log,
};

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
    // a new file over it. Its only entry is on the previous day, and its lines
    // end differently, which the blank line and the new entry follow.
    let replacement = dir.path().join("replacement.txt");
    fs::write(&replacement, b"2026-11-25 17:00: other\r\n").unwrap();
    fs::rename(&replacement, &path).unwrap();

    append(&path, dt(26, 10, 0), "c").unwrap();
    assert_eq!(
        fs::read(&path).unwrap(),
        b"2026-11-25 17:00: other\r\n\r\n2026-11-26 10:00: c\r\n"
    );
}

/// `text` as UTF-16 with a byte order mark, as some Windows programs save it.
fn utf16(text: &str, to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    std::iter::once(0xFEFF)
        .chain(text.encode_utf16())
        .flat_map(to_bytes)
        .collect()
}

#[test]
fn append_refuses_a_utf16_file_and_leaves_it_as_it_is() {
    let text = "2026-11-25 17:00: a\r\n";
    for (mark, original) in [
        ([0xFF, 0xFE], utf16(text, u16::to_le_bytes)),
        ([0xFE, 0xFF], utf16(text, u16::to_be_bytes)),
        // Nothing but the byte order mark.
        ([0xFF, 0xFE], vec![0xFF, 0xFE]),
        ([0xFE, 0xFF], vec![0xFE, 0xFF]),
    ] {
        assert_eq!(original[..2], mark);
        let dir = tempdir().unwrap();
        let path = dir.path().join("t.txt");
        fs::write(&path, &original).unwrap();

        let error = append(&path, dt(26, 9, 0), "b").expect_err("appended to UTF-16");

        let message = error.to_string();
        assert!(message.contains("UTF-16"), "{message}");
        assert_eq!(fs::read(&path).unwrap(), original, "{mark:02X?}");
    }
}

#[test]
fn append_does_not_refuse_a_file_without_an_encoding_marker() {
    // Without a byte order mark the encoding is not guessed: a file that is not
    // UTF-8 is only reported when read, and entries are added in UTF-8.
    let latin1 = b"2026-11-26 08:30: caf\xE9\n".to_vec();
    let utf16_without_mark: Vec<u8> = "2026-11-25 17:00: a\r\n"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    for original in [latin1, utf16_without_mark] {
        let dir = tempdir().unwrap();
        let path = dir.path().join("t.txt");
        fs::write(&path, &original).unwrap();

        append(&path, dt(26, 9, 0), "b").unwrap();

        let written = fs::read(&path).unwrap();
        assert!(written.starts_with(&original), "{written:02X?}");
        assert!(
            written.ends_with(b"2026-11-26 09:00: b\n"),
            "{written:02X?}"
        );
    }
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
fn correction_uses_fresh_file_content() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    fs::write(&path, b"2026-11-26 09:15: Mail\n").unwrap();
    // Another program appends after the file was last read by us.
    let mut outside = fs::OpenOptions::new().append(true).open(&path).unwrap();
    outside.write_all(b"2026-11-26 09:40: outside\n").unwrap();
    drop(outside);

    append(&path, dt(26, 10, 0), "+10 x").unwrap();

    let contents = String::from_utf8(fs::read(&path).unwrap()).unwrap();
    assert_eq!(contents.lines().last(), Some("2026-11-26 09:50: x"));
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

    let write = AppendFileError::Write {
        error: std::io::Error::other("disk full"),
        outcome: WriteOutcome::Partial,
    };
    assert_eq!(write.to_string(), "disk full");

    let not_synced = AppendFileError::NotSynced(std::io::Error::other("sync failed"));
    assert_eq!(not_synced.to_string(), "sync failed");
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

#[test]
fn log_file_status_tells_file_and_folder_apart() {
    let dir = tempdir().unwrap();
    let folder = dir.path().join("logs");
    let path = folder.join("t.txt");
    let status = || log_file_status(&path).unwrap();

    assert_eq!(status(), LogFileStatus::FolderMissing);
    // Asking creates nothing.
    assert!(!folder.exists());

    fs::create_dir(&folder).unwrap();
    assert_eq!(status(), LogFileStatus::Missing);
    assert!(!path.exists());

    // An empty file is there.
    fs::write(&path, b"").unwrap();
    assert_eq!(status(), LogFileStatus::Exists);
}

#[test]
fn log_file_status_of_a_bare_file_name_looks_in_the_current_folder() {
    // The tests run in the folder of the crate.
    assert_eq!(
        log_file_status(Path::new("Cargo.toml")).unwrap(),
        LogFileStatus::Exists
    );
    assert_eq!(
        log_file_status(Path::new("no-such-log.txt")).unwrap(),
        LogFileStatus::Missing
    );
}

#[cfg(unix)]
#[test]
fn log_file_status_of_a_link_is_that_of_the_file_it_leads_to() {
    use std::os::unix::fs::symlink;

    let dir = tempdir().unwrap();
    let path = dir.path().join("t.txt");
    // Appending writes to the target of a link, so its folder is what counts.
    symlink("second", &path).unwrap();
    symlink("elsewhere/t.txt", dir.path().join("second")).unwrap();
    let status = || log_file_status(&path).unwrap();

    assert_eq!(status(), LogFileStatus::FolderMissing);
    assert!(append(&path, dt(26, 9, 0), "a").is_err());

    fs::create_dir(dir.path().join("elsewhere")).unwrap();
    assert_eq!(status(), LogFileStatus::Missing);

    append(&path, dt(26, 9, 0), "a").unwrap();
    assert_eq!(status(), LogFileStatus::Exists);
}

#[cfg(unix)]
#[test]
fn log_file_status_reports_what_it_cannot_tell() {
    use std::os::unix::fs::symlink;

    // Links in a circle lead nowhere.
    let dir = tempdir().unwrap();
    let path = dir.path().join("a");
    symlink("b", &path).unwrap();
    symlink("a", dir.path().join("b")).unwrap();

    assert!(log_file_status(&path).is_err());
}

/// Whether a file holding `bytes` counts as unrelated to a time log.
fn unrelated(bytes: &[u8]) -> bool {
    let dir = tempdir().unwrap();
    let path = dir.path().join("chosen.txt");
    fs::write(&path, bytes).unwrap();
    is_unrelated_log(&path).unwrap()
}

#[test]
fn unrelated_text_without_entries() {
    assert!(unrelated(b"milk\neggs\n"));
}

#[test]
fn comment_only_is_unrelated() {
    assert!(unrelated(b"# notes\n"));
}

#[test]
fn utf16_text_is_unrelated() {
    assert!(unrelated(b"\xFF\xFEa\x00\n\x00"));
}

#[test]
fn empty_blank_and_bom_only_are_not_unrelated() {
    assert!(!unrelated(b""));
    assert!(!unrelated(b"\n \r\n\t\n"));
    assert!(!unrelated(b"\xEF\xBB\xBF\n"));
}

#[test]
fn a_log_with_one_entry_among_junk_is_not_unrelated() {
    assert!(!unrelated(b"junk\n2026-12-06 09:00: arrived\n"));
}

#[test]
fn missing_file_is_not_unrelated() {
    let dir = tempdir().unwrap();
    assert!(!is_unrelated_log(&dir.path().join("nope.txt")).unwrap());
}
