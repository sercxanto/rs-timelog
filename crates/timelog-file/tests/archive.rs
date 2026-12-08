//! Archiving against real files in temporary directories.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use tempfile::{TempDir, tempdir};
use timelog_core::{ArchiveRefusal, DEFAULT_VIRTUAL_MIDNIGHT, YearMonth};
use timelog_file::{
    ARCHIVE_BACKUP_NAME, ARCHIVE_MARKER_NAME, ArchiveFileError, Archived, Recovery,
    archive_file_path, archive_log, dismiss_interrupted_archiving, recover_archiving,
};

const VM: chrono::NaiveTime = DEFAULT_VIRTUAL_MIDNIGHT;

/// August, September and October; October stays.
const LOG: &[u8] = b"# header\n2026-08-03 08:00: arrived\n2026-08-03 09:00: A\n\n2026-09-01 08:00: arrived\n2026-09-01 09:00: B\n\n2026-10-01 08:00: arrived\n2026-10-01 09:00: C\n";
const AUGUST: &[u8] = b"# header\n2026-08-03 08:00: arrived\n2026-08-03 09:00: A\n";
const SEPTEMBER: &[u8] = b"\n2026-09-01 08:00: arrived\n2026-09-01 09:00: B\n";
const REMAINDER: &[u8] = b"\n2026-10-01 08:00: arrived\n2026-10-01 09:00: C\n";

fn cutoff() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 1).unwrap()
}

fn ym(year: i32, month: u32) -> YearMonth {
    YearMonth { year, month }
}

struct Setup {
    _temp: TempDir,
    log: PathBuf,
    dir: PathBuf,
}

impl Setup {
    fn new(log: &[u8]) -> Self {
        let temp = tempdir().unwrap();
        let path = temp.path().join("timelog.txt");
        fs::write(&path, log).unwrap();
        Self {
            log: path,
            dir: temp.path().join("archive"),
            _temp: temp,
        }
    }

    fn archive(&self) -> Result<Option<Archived>, ArchiveFileError> {
        archive_log(&self.log, &self.dir, cutoff(), VM)
    }

    fn month_file(&self, year: i32, month: u32) -> PathBuf {
        archive_file_path(&self.dir, ym(year, month))
    }

    fn backup(&self) -> PathBuf {
        self.dir.join(ARCHIVE_BACKUP_NAME)
    }

    fn marker(&self) -> PathBuf {
        self.dir.join(ARCHIVE_MARKER_NAME)
    }

    fn log_bytes(&self) -> Vec<u8> {
        fs::read(&self.log).unwrap()
    }

    /// What the archive folder holds, sorted, relative to it; empty if it does not exist.
    fn archive_files(&self) -> Vec<String> {
        fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
            let Ok(read) = fs::read_dir(dir) else { return };
            for entry in read {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    walk(&path, base, out);
                } else {
                    let name = path.strip_prefix(base).unwrap();
                    out.push(name.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.dir, &self.dir, &mut out);
        out.sort();
        out
    }

    /// Sets up the state of a run that stopped in step 6: backup and marker as
    /// step 4 leaves them, the log as given.
    fn interrupted(&self, backup: &[u8], cut: std::ops::Range<usize>, log_now: &[u8]) {
        self.interrupted_as(self.log.to_str().unwrap(), backup, cut, log_now);
    }

    /// The same, with the marker naming the log as `log_text`.
    fn interrupted_as(
        &self,
        log_text: &str,
        backup: &[u8],
        cut: std::ops::Range<usize>,
        log_now: &[u8],
    ) {
        fs::create_dir_all(&self.dir).unwrap();
        fs::write(self.backup(), backup).unwrap();
        fs::write(
            self.marker(),
            marker_text(log_text, (cut.start, cut.end), backup),
        )
        .unwrap();
        fs::write(&self.log, log_now).unwrap();
    }
}

fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// `cut` is start and end, which need not be a valid range.
fn marker_text(log: &str, cut: (usize, usize), backup: &[u8]) -> String {
    format!(
        "log={log}\ncut-start={}\ncut-end={}\nchecksum={}\n",
        cut.0,
        cut.1,
        fnv1a64_hex(backup)
    )
}

/// The cut of `LOG`: everything up to the end of the September entries.
fn cut_of_log() -> std::ops::Range<usize> {
    0..LOG.len() - REMAINDER.len()
}

#[test]
fn archives_months_into_year_folders_and_shortens_log() {
    let setup = Setup::new(LOG);

    let result = setup.archive().unwrap();

    assert_eq!(
        result,
        Some(Archived {
            months: 2,
            entries: 4
        })
    );
    assert_eq!(fs::read(setup.month_file(2026, 8)).unwrap(), AUGUST);
    assert_eq!(fs::read(setup.month_file(2026, 9)).unwrap(), SEPTEMBER);
    assert_eq!(setup.log_bytes(), REMAINDER);
    assert_eq!(
        setup.archive_files(),
        ["2026/timelog_2026-08.txt", "2026/timelog_2026-09.txt"]
    );
}

#[test]
fn archive_file_path_has_year_folder_and_two_digit_month() {
    assert_eq!(
        archive_file_path(Path::new("/a"), ym(2020, 1)),
        Path::new("/a").join("2020").join("timelog_2020-01.txt")
    );
    assert_eq!(
        archive_file_path(Path::new("/a"), ym(987, 12)),
        Path::new("/a").join("0987").join("timelog_0987-12.txt")
    );
}

#[test]
fn second_run_after_success_has_nothing_to_do() {
    let setup = Setup::new(LOG);
    setup.archive().unwrap();

    assert_eq!(setup.archive().unwrap(), None);
    assert_eq!(setup.log_bytes(), REMAINDER);
    assert_eq!(fs::read(setup.month_file(2026, 9)).unwrap(), SEPTEMBER);
}

#[test]
fn crlf_log_is_split_byte_for_byte() {
    let log = b"2026-08-03 08:00: arrived\r\n2026-08-03 09:00: A\n\r\n2026-09-01 08:00: arrived\r\n# note\r\n2026-10-01 08:00: arrived\r\n";
    let setup = Setup::new(log);

    setup.archive().unwrap().unwrap();

    let august = fs::read(setup.month_file(2026, 8)).unwrap();
    let september = fs::read(setup.month_file(2026, 9)).unwrap();
    let rest = setup.log_bytes();
    assert_eq!(
        august,
        b"2026-08-03 08:00: arrived\r\n2026-08-03 09:00: A\n"
    );
    assert_eq!(september, b"\r\n2026-09-01 08:00: arrived\r\n");
    assert_eq!(rest, b"# note\r\n2026-10-01 08:00: arrived\r\n");
    assert_eq!([august, september, rest].concat(), log);
}

#[test]
fn appends_to_existing_month_file_without_final_newline() {
    let setup =
        Setup::new(b"2026-09-15 08:00: arrived\n2026-09-15 09:00: B\n2026-10-01 08:00: x\n");
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, "2026-09-01 08:00: arrived").unwrap();

    setup.archive().unwrap().unwrap();

    assert_eq!(
        fs::read(&existing).unwrap(),
        b"2026-09-01 08:00: arrived\n2026-09-15 08:00: arrived\n2026-09-15 09:00: B\n"
    );
    assert_eq!(setup.log_bytes(), b"2026-10-01 08:00: x\n");
}

#[test]
fn existing_month_file_keeps_its_own_line_ending_for_the_missing_terminator() {
    let setup = Setup::new(b"2026-09-15 08:00: arrived\n2026-10-01 08:00: x\n");
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, "2026-09-01 08:00: a\r\n2026-09-02 08:00: b").unwrap();

    setup.archive().unwrap().unwrap();

    assert_eq!(
        fs::read(&existing).unwrap(),
        b"2026-09-01 08:00: a\r\n2026-09-02 08:00: b\r\n2026-09-15 08:00: arrived\n"
    );
}

#[test]
fn existing_month_file_without_terminator_or_line_ending_gets_the_logs() {
    let setup = Setup::new(b"2026-09-15 08:00: arrived\r\n2026-10-01 08:00: x\r\n");
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, "2026-09-01 08:00: a").unwrap();

    setup.archive().unwrap().unwrap();

    assert_eq!(
        fs::read(&existing).unwrap(),
        b"2026-09-01 08:00: a\r\n2026-09-15 08:00: arrived\r\n"
    );
}

#[test]
fn overlapping_existing_month_file_refuses_without_writing() {
    let setup = Setup::new(LOG);
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, "2026-09-01 08:30: later than the new ones\n").unwrap();

    let error = setup.archive().unwrap_err();

    let ArchiveFileError::Overlap {
        file,
        latest,
        earliest_new,
    } = error
    else {
        panic!("expected an overlap");
    };
    assert_eq!(file, existing);
    assert_eq!(latest.to_string(), "2026-09-01 08:30:00");
    assert_eq!(earliest_new.to_string(), "2026-09-01 08:00:00");
    assert_eq!(setup.log_bytes(), LOG);
    assert_eq!(
        fs::read(&existing).unwrap(),
        b"2026-09-01 08:30: later than the new ones\n"
    );
    // The August file is not written either, and no backup or marker is left.
    assert_eq!(setup.archive_files(), ["2026/timelog_2026-09.txt"]);
}

#[test]
fn existing_file_with_an_equal_latest_entry_counts_as_overlap() {
    let setup = Setup::new(LOG);
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, "2026-09-01 08:00: same minute\n").unwrap();

    assert!(matches!(
        setup.archive(),
        Err(ArchiveFileError::Overlap { .. })
    ));
    assert_eq!(setup.log_bytes(), LOG);
}

#[test]
fn month_already_in_archive_is_not_added_twice() {
    let setup = Setup::new(LOG);
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    let before = [b"2026-08-31 08:00: old\n".as_slice(), SEPTEMBER].concat();
    fs::write(&existing, &before).unwrap();

    setup.archive().unwrap().unwrap();

    assert_eq!(fs::read(&existing).unwrap(), before);
    assert_eq!(fs::read(setup.month_file(2026, 8)).unwrap(), AUGUST);
    assert_eq!(setup.log_bytes(), REMAINDER);
}

#[test]
fn month_in_archive_lacking_only_the_final_terminator_is_not_added_twice() {
    let setup = Setup::new(LOG);
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    let before = &SEPTEMBER[..SEPTEMBER.len() - 1];
    fs::write(&existing, before).unwrap();

    setup.archive().unwrap().unwrap();

    assert_eq!(fs::read(&existing).unwrap(), before);
    assert_eq!(setup.log_bytes(), REMAINDER);
}

#[test]
fn text_that_only_ends_alike_is_not_taken_for_the_month() {
    // The last line of the existing file ends with the month's lines, but does
    // not start where they start: it must not count as already archived.
    let setup = Setup::new(b"2026-09-15 08:00: arrived\n2026-10-01 08:00: x\n");
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(
        &existing,
        "2026-09-20 08:00: see 2026-09-15 08:00: arrived\n",
    )
    .unwrap();

    assert!(matches!(
        setup.archive(),
        Err(ArchiveFileError::Overlap { .. })
    ));
    assert_eq!(
        setup.log_bytes(),
        b"2026-09-15 08:00: arrived\n2026-10-01 08:00: x\n"
    );
}

#[test]
fn archiving_everything_leaves_empty_log() {
    let setup = Setup::new(b"2026-09-01 08:00: arrived\n2026-09-01 09:00: A");

    setup.archive().unwrap().unwrap();

    assert_eq!(setup.log_bytes(), b"");
    assert_eq!(
        fs::read(setup.month_file(2026, 9)).unwrap(),
        b"2026-09-01 08:00: arrived\n2026-09-01 09:00: A\n"
    );
    assert_eq!(setup.archive_files(), ["2026/timelog_2026-09.txt"]);
}

#[test]
fn unterminated_last_line_gets_the_logs_line_ending() {
    let setup = Setup::new(b"2026-09-01 08:00: arrived\r\n2026-09-01 09:00: A");

    setup.archive().unwrap().unwrap();

    assert_eq!(setup.log_bytes(), b"");
    assert_eq!(
        fs::read(setup.month_file(2026, 9)).unwrap(),
        b"2026-09-01 08:00: arrived\r\n2026-09-01 09:00: A\r\n"
    );
}

#[test]
fn bom_stays_in_the_log_and_never_reaches_month_files() {
    let log = [b"\xEF\xBB\xBF".as_slice(), LOG].concat();
    let setup = Setup::new(&log);

    setup.archive().unwrap().unwrap();

    assert_eq!(
        setup.log_bytes(),
        [b"\xEF\xBB\xBF".as_slice(), REMAINDER].concat()
    );
    assert_eq!(fs::read(setup.month_file(2026, 8)).unwrap(), AUGUST);
    assert_eq!(fs::read(setup.month_file(2026, 9)).unwrap(), SEPTEMBER);
}

#[test]
fn archiving_everything_with_a_bom_leaves_only_the_bom() {
    let setup = Setup::new(b"\xEF\xBB\xBF2026-09-01 08:00: arrived\n");

    setup.archive().unwrap().unwrap();

    assert_eq!(setup.log_bytes(), b"\xEF\xBB\xBF");
    assert_eq!(
        fs::read(setup.month_file(2026, 9)).unwrap(),
        b"2026-09-01 08:00: arrived\n"
    );
}

#[test]
fn refusal_writes_nothing() {
    let setup = Setup::new(
        b"2026-09-01 08:00: arrived\nnonsense\n2026-09-01 09:00: A\n2026-10-01 08:00: x\n",
    );

    let error = setup.archive().unwrap_err();

    assert!(
        matches!(&error, ArchiveFileError::Refused(ArchiveRefusal::InvalidLines(l)) if l[0].line == 2),
        "{error:?}"
    );
    assert!(!setup.dir.exists(), "no archive folder may be created");
    assert_eq!(
        setup.log_bytes(),
        b"2026-09-01 08:00: arrived\nnonsense\n2026-09-01 09:00: A\n2026-10-01 08:00: x\n"
    );
}

#[test]
fn utf16_log_is_refused_without_writing() {
    let setup = Setup::new(b"\xFF\xFEx");

    assert!(matches!(
        setup.archive(),
        Err(ArchiveFileError::Refused(ArchiveRefusal::Utf16))
    ));
    assert!(!setup.dir.exists());
}

#[test]
fn nothing_due_writes_nothing() {
    let setup = Setup::new(b"2026-10-01 08:00: arrived\n");

    assert_eq!(setup.archive().unwrap(), None);
    assert!(!setup.dir.exists(), "no archive folder may be created");
    assert_eq!(setup.log_bytes(), b"2026-10-01 08:00: arrived\n");
}

#[test]
fn utf16_month_file_is_refused_without_writing() {
    let setup = Setup::new(LOG);
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, b"\xFF\xFE2\x000\x00").unwrap();

    let error = setup.archive().unwrap_err();

    assert!(
        matches!(error, ArchiveFileError::Refused(ArchiveRefusal::Utf16)),
        "{error:?}"
    );
    assert_eq!(setup.log_bytes(), LOG);
    assert_eq!(fs::read(&existing).unwrap(), b"\xFF\xFE2\x000\x00");
    assert_eq!(setup.archive_files(), ["2026/timelog_2026-09.txt"]);
}

#[test]
fn unreadable_month_file_stops_before_writing() {
    let setup = Setup::new(LOG);
    // A directory where the file should be: reading it fails.
    fs::create_dir_all(setup.month_file(2026, 9)).unwrap();

    assert!(matches!(setup.archive(), Err(ArchiveFileError::Io(_))));
    assert_eq!(setup.log_bytes(), LOG);
    assert!(!setup.month_file(2026, 8).exists());
    assert!(!setup.backup().exists());
    assert!(!setup.marker().exists());
}

#[test]
fn leftover_older_backup_is_replaced() {
    let setup = Setup::new(LOG);
    fs::create_dir_all(&setup.dir).unwrap();
    fs::write(setup.backup(), "an older backup").unwrap();

    setup.archive().unwrap().unwrap();

    assert!(!setup.backup().exists());
    assert!(!setup.marker().exists());
}

#[test]
fn failing_check_removes_the_older_backup_too() {
    let setup = Setup::new(LOG);
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    fs::write(&existing, "2026-09-30 08:00: x\n").unwrap();
    fs::write(setup.backup(), "an older backup").unwrap();

    assert!(setup.archive().is_err());

    assert!(!setup.backup().exists());
}

#[cfg(unix)]
#[test]
fn symlinked_log_is_rewritten_through_the_link() {
    let temp = tempdir().unwrap();
    let data = temp.path().join("data");
    fs::create_dir(&data).unwrap();
    let real = data.join("real.txt");
    fs::write(&real, LOG).unwrap();
    let link = temp.path().join("timelog.txt");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    archive_log(&link, &temp.path().join("archive"), cutoff(), VM)
        .unwrap()
        .unwrap();

    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read(&real).unwrap(), REMAINDER);
}

#[cfg(unix)]
#[test]
fn log_path_with_a_line_break_is_refused_without_writing() {
    let temp = tempdir().unwrap();
    let log = temp.path().join("time\nlog.txt");
    fs::write(&log, LOG).unwrap();
    let dir = temp.path().join("archive");

    let error = archive_log(&log, &dir, cutoff(), VM).unwrap_err();

    assert!(
        matches!(&error, ArchiveFileError::Io(e) if e.kind() == std::io::ErrorKind::InvalidInput),
        "{error:?}"
    );
    assert!(!dir.exists());
    assert_eq!(fs::read(&log).unwrap(), LOG);
}

#[test]
fn recovery_without_marker_or_folder_is_clean() {
    let setup = Setup::new(LOG);
    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::Clean
    ));
    fs::create_dir_all(&setup.dir).unwrap();
    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::Clean
    ));
}

#[test]
fn recovery_finishes_when_log_is_the_backup_without_its_cut() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), REMAINDER);

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::Finished
    ));

    assert!(!setup.marker().exists());
    assert!(!setup.backup().exists());
    assert_eq!(setup.log_bytes(), REMAINDER);
}

#[test]
fn recovery_with_bom_compares_with_the_remainder_including_the_bom() {
    let backup = [b"\xEF\xBB\xBF".as_slice(), LOG].concat();
    let setup = Setup::new(&backup);
    let cut = 3..backup.len() - REMAINDER.len();
    setup.interrupted(
        &backup,
        cut,
        &[b"\xEF\xBB\xBF".as_slice(), REMAINDER].concat(),
    );

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::Finished
    ));
}

#[test]
fn recovery_notices_that_nothing_was_rewritten() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), LOG);

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NotStarted
    ));

    assert!(!setup.marker().exists());
    assert!(!setup.backup().exists());
    assert_eq!(setup.log_bytes(), LOG);
}

#[test]
fn recovery_of_an_emptied_log_needs_the_user_and_keeps_everything() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), b"");

    let recovery = recover_archiving(&setup.log, &setup.dir).unwrap();

    let Recovery::NeedsUser { backup } = recovery else {
        panic!("expected NeedsUser");
    };
    assert_eq!(backup, setup.backup());
    assert_eq!(fs::read(setup.backup()).unwrap(), LOG);
    assert!(setup.marker().exists());
    assert_eq!(setup.log_bytes(), b"");
}

#[test]
fn recovery_of_a_half_written_log_needs_the_user() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), &REMAINDER[..10]);

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));
    assert!(setup.marker().exists());
    assert!(setup.backup().exists());
}

#[test]
fn recovery_of_an_edited_log_needs_the_user() {
    let setup = Setup::new(LOG);
    let mut edited = REMAINDER.to_vec();
    edited.extend_from_slice(b"2026-10-02 08:00: new\n");
    setup.interrupted(LOG, cut_of_log(), &edited);

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));
    assert_eq!(setup.log_bytes(), edited);
}

#[test]
fn recovery_with_wrong_backup_checksum_needs_the_user() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), REMAINDER);
    fs::write(setup.backup(), [LOG, b"x"].concat()).unwrap();

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));
    assert!(setup.marker().exists());
}

#[test]
fn recovery_with_missing_backup_needs_the_user() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), REMAINDER);
    fs::remove_file(setup.backup()).unwrap();

    let Recovery::NeedsUser { backup } = recover_archiving(&setup.log, &setup.dir).unwrap() else {
        panic!("expected NeedsUser");
    };
    assert_eq!(backup, setup.backup());
    assert!(setup.marker().exists());
}

#[test]
fn recovery_with_missing_log_needs_the_user() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), REMAINDER);
    fs::remove_file(&setup.log).unwrap();

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));
    assert!(setup.marker().exists());
    assert!(setup.backup().exists());
}

#[test]
fn recovery_with_malformed_marker_needs_the_user() {
    let setup = Setup::new(LOG);
    let log = setup.log.to_str().unwrap();
    let good = marker_text(log, (0, cut_of_log().end), LOG);
    let bad_markers = [
        String::new(),
        "garbage".to_owned(),
        good.replace("cut-end=", "cut-end=x"),
        good.replace("checksum=", "sum="),
        // No line names the log: it is not known to be another one's.
        good.replace("log=", "path="),
        format!("{good}extra=1\n"),
        format!("{good}cut-end=1\n"),
        // The cut ends beyond the backup, or is empty.
        marker_text(log, (0, LOG.len() + 1), LOG),
        marker_text(log, (5, 5), LOG),
        marker_text(log, (7, 5), LOG),
    ];
    for marker in bad_markers {
        setup.interrupted(LOG, cut_of_log(), REMAINDER);
        fs::write(setup.marker(), &marker).unwrap();

        assert!(
            matches!(
                recover_archiving(&setup.log, &setup.dir).unwrap(),
                Recovery::NeedsUser { .. }
            ),
            "{marker:?}"
        );
        assert!(setup.marker().exists(), "{marker:?}");
        assert!(setup.backup().exists(), "{marker:?}");
        assert_eq!(setup.log_bytes(), REMAINDER, "{marker:?}");
    }
}

#[test]
fn recovery_ignores_a_marker_for_another_log() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), b"");
    let other = setup.log.with_file_name("other.txt");

    assert!(matches!(
        recover_archiving(&other, &setup.dir).unwrap(),
        Recovery::Clean
    ));

    assert!(setup.marker().exists());
    assert!(setup.backup().exists());
}

#[test]
fn dismissing_removes_only_the_marker() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), b"");

    dismiss_interrupted_archiving(&setup.dir).unwrap();

    assert!(!setup.marker().exists());
    assert_eq!(fs::read(setup.backup()).unwrap(), LOG);
    assert_eq!(setup.log_bytes(), b"");
    // Dismissing again, or without a folder, is fine.
    dismiss_interrupted_archiving(&setup.dir).unwrap();
    dismiss_interrupted_archiving(&setup.dir.join("nowhere")).unwrap();
}

#[test]
fn archive_log_reports_an_interruption_that_needs_the_user_and_changes_nothing() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), b"");

    let error = setup.archive().unwrap_err();

    let ArchiveFileError::Interrupted { backup } = error else {
        panic!("expected Interrupted");
    };
    assert_eq!(backup, setup.backup());
    assert_eq!(setup.log_bytes(), b"");
    assert_eq!(fs::read(setup.backup()).unwrap(), LOG);
    assert!(setup.marker().exists());
    // No archive file and no temporary file either.
    assert_eq!(
        setup.archive_files(),
        ["archiving-in-progress", "timelog-backup.txt"]
    );
}

#[test]
fn archive_log_resolves_a_finished_interruption_first() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), REMAINDER);

    // Nothing is due any more; the leftovers are cleaned up on the way.
    assert_eq!(setup.archive().unwrap(), None);

    assert!(!setup.marker().exists());
    assert!(!setup.backup().exists());
}

#[test]
fn archive_log_refuses_while_the_marker_belongs_to_another_log() {
    let setup = Setup::new(LOG);
    fs::create_dir_all(&setup.dir).unwrap();
    let marker = marker_text("/somewhere/else/timelog.txt", (0, 5), b"other");
    fs::write(setup.marker(), &marker).unwrap();
    fs::write(setup.backup(), b"the backup of the other log").unwrap();

    let error = setup.archive().unwrap_err();

    let ArchiveFileError::Io(io) = &error else {
        panic!("expected an I/O error, got {error:?}");
    };
    assert_eq!(io.kind(), std::io::ErrorKind::Other);
    let message = error.to_string();
    assert!(
        message.contains(setup.marker().to_str().unwrap()),
        "{message}"
    );
    assert!(message.contains("another log file"), "{message}");
    assert_eq!(fs::read(setup.marker()).unwrap(), marker.as_bytes());
    assert_eq!(
        fs::read(setup.backup()).unwrap(),
        b"the backup of the other log"
    );
    assert_eq!(setup.log_bytes(), LOG);
    assert_eq!(
        setup.archive_files(),
        ["archiving-in-progress", "timelog-backup.txt"]
    );
}

#[test]
fn marker_naming_the_log_in_another_spelling_is_ours() {
    let setup = Setup::new(LOG);
    let dotted = format!("{}/./timelog.txt", setup.log.parent().unwrap().display());
    setup.interrupted_as(&dotted, LOG, cut_of_log(), b"");

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));
    assert!(matches!(
        setup.archive(),
        Err(ArchiveFileError::Interrupted { .. })
    ));
    assert_eq!(setup.log_bytes(), b"");
    assert!(setup.marker().exists());
}

#[cfg(unix)]
#[test]
fn marker_naming_the_log_through_a_symlink_is_ours() {
    let setup = Setup::new(LOG);
    let link = setup.log.with_file_name("link.txt");
    std::os::unix::fs::symlink(&setup.log, &link).unwrap();
    // The marker says link.txt, the log is given as timelog.txt, and the other
    // way round.
    setup.interrupted_as(link.to_str().unwrap(), LOG, cut_of_log(), REMAINDER);
    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::Finished
    ));

    setup.interrupted_as(setup.log.to_str().unwrap(), LOG, cut_of_log(), b"");
    assert!(matches!(
        recover_archiving(&link, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));
}

#[test]
fn marker_with_crlf_line_ends_is_read() {
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), b"");
    let crlf = fs::read_to_string(setup.marker())
        .unwrap()
        .replace('\n', "\r\n");
    fs::write(setup.marker(), &crlf).unwrap();

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));

    fs::write(&setup.log, REMAINDER).unwrap();
    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::Finished
    ));
    assert!(!setup.marker().exists());
}

#[cfg(unix)]
#[test]
fn log_symlinked_to_a_file_archiving_writes_is_refused_without_writing() {
    let months = [
        "timelog-backup.txt",
        "archiving-in-progress",
        ".timelog-backup.txt.tmp",
        ".archiving-in-progress.tmp",
        "2026/timelog_2026-09.txt",
    ];
    for target in months {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("archive");
        let target = dir.join(target);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, LOG).unwrap();
        let log = temp.path().join("timelog.txt");
        std::os::unix::fs::symlink(&target, &log).unwrap();

        let error = archive_log(&log, &dir, cutoff(), VM).unwrap_err();

        // A marker that is not one is for the user to look at, before anything else.
        let expected = if target.ends_with(ARCHIVE_MARKER_NAME) {
            matches!(&error, ArchiveFileError::Interrupted { .. })
        } else {
            matches!(&error, ArchiveFileError::Io(e) if e.kind() == std::io::ErrorKind::InvalidInput)
        };
        assert!(expected, "{target:?}: {error:?}");
        assert_eq!(fs::read(&target).unwrap(), LOG, "{target:?}");
        assert!(fs::symlink_metadata(&log).unwrap().file_type().is_symlink());
        assert!(!dir.join("2026/timelog_2026-08.txt").exists(), "{target:?}");
    }
}

#[test]
fn overlap_is_decided_by_time_not_by_position() {
    let setup = Setup::new(b"2026-09-15 08:00: arrived\n2026-10-01 08:00: x\n");
    let existing = setup.month_file(2026, 9);
    fs::create_dir_all(existing.parent().unwrap()).unwrap();
    // The last line is early, but an earlier line is later than the new entry.
    let before = b"2026-09-20 08:00: later\n2026-09-01 08:00: earlier\n";
    fs::write(&existing, before).unwrap();

    assert!(matches!(
        setup.archive(),
        Err(ArchiveFileError::Overlap { .. })
    ));
    assert_eq!(fs::read(&existing).unwrap(), before);
    assert_eq!(
        setup.log_bytes(),
        b"2026-09-15 08:00: arrived\n2026-10-01 08:00: x\n"
    );
}

#[test]
fn leftover_temporary_files_of_a_crash_do_not_break_archiving() {
    let setup = Setup::new(LOG);
    fs::create_dir_all(&setup.dir).unwrap();
    fs::write(setup.dir.join(".timelog-backup.txt.tmp"), "half a backup").unwrap();
    fs::write(setup.dir.join(".archiving-in-progress.tmp"), "log=").unwrap();

    setup.archive().unwrap().unwrap();

    assert_eq!(setup.log_bytes(), REMAINDER);
    assert!(!setup.backup().exists());
    assert!(!setup.marker().exists());
}

#[test]
fn crash_after_truncation_leaves_everything_for_the_user() {
    // What a crash in step 6 leaves: the log emptied, marker and backup in place.
    let setup = Setup::new(LOG);
    setup.interrupted(LOG, cut_of_log(), b"");
    fs::create_dir_all(setup.month_file(2026, 8).parent().unwrap()).unwrap();
    fs::write(setup.month_file(2026, 8), AUGUST).unwrap();
    fs::write(setup.month_file(2026, 9), SEPTEMBER).unwrap();

    assert!(matches!(
        recover_archiving(&setup.log, &setup.dir).unwrap(),
        Recovery::NeedsUser { .. }
    ));
    assert!(matches!(
        setup.archive(),
        Err(ArchiveFileError::Interrupted { .. })
    ));
    assert_eq!(fs::read(setup.backup()).unwrap(), LOG);
    assert!(setup.marker().exists());
    assert_eq!(setup.log_bytes(), b"");

    dismiss_interrupted_archiving(&setup.dir).unwrap();

    assert!(!setup.marker().exists());
    assert_eq!(fs::read(setup.backup()).unwrap(), LOG);
    assert_eq!(fs::read(setup.month_file(2026, 9)).unwrap(), SEPTEMBER);
}
