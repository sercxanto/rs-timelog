//! Archiving old months: the commands the user interface calls, what the main
//! window learns about it, and the guard that keeps entries from being added
//! while an interrupted archiving needs the user.
//!
//! The work itself is done by `timelog-file`; see the
//! [design](../../../docs/superpowers/specs/2026-12-08-archive-design.md).
//! Every command here holds the lock on the settings for its whole run, as
//! `add_entry_at` does, so that archiving and appending never run at the same
//! time.

use std::io;
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, NaiveDateTime};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use timelog_core::settings::LogPathError;
use timelog_core::{
    ArchiveRefusal, ParsedLog, archive_cutoff, archive_due, format_timestamp, oldest_kept_month,
    virtual_day,
};
use timelog_file::{
    ArchiveFileError, Recovery, archive_log, dismiss_interrupted_archiving, read_log,
    recover_archiving,
};

use crate::commands::{append_blocked, now, read_error};
use crate::dto::{
    ArchiveDueView, ArchivePreviewView, ArchiveResultView, CommandError, MessageCode as Code,
    MessageView,
};
use crate::state::{AppState, Config, resolve_archive_dir, with_system_env};

/// How many line numbers a message names; the rest is left to the editor.
const LINES_NAMED: usize = 20;

/// The log file and the archive folder the settings stand for.
struct Target {
    log: PathBuf,
    dir: PathBuf,
}

/// What `config` says about where to archive, if archiving is on and possible.
fn target(config: &Config) -> Result<Target, CommandError> {
    if !config.settings.archive {
        return Err(CommandError::io(
            "Archiving is not turned on in the settings.",
            MessageView::new(Code::ArchiveDisabled),
        ));
    }
    // As for appending, which the settings file may leave open.
    if config.log_file_unknown {
        return Err(append_blocked(config));
    }
    let log = config.log_path();
    let dir = with_system_env(|env| resolve_archive_dir(&config.settings, &log, env)).map_err(
        |error| {
            let configured = config
                .settings
                .archive_folder
                .as_ref()
                .map(|folder| folder.display().to_string())
                .unwrap_or_default();
            let why = folder_problem(error);
            CommandError::io(
                format!("The archive folder {configured:?} cannot be used: {why}"),
                // The cause is in the English message only: the localized text
                // names the rules for a folder.
                MessageView::new(Code::ArchiveFolderInvalid).with_value(configured),
            )
        },
    )?;
    Ok(Target { log, dir })
}

/// Why a configured archive folder cannot be used.
fn folder_problem(error: LogPathError) -> &'static str {
    match error {
        LogPathError::NotUnicode => "it is not valid Unicode",
        LogPathError::ControlCharacters => "it contains control characters",
        LogPathError::NotAbsolute => "it must be absolute or start with ~/",
    }
}

/// What archiving would move as of `now`, and where to.
#[tauri::command(async)]
pub fn get_archive_preview(state: State<'_, AppState>) -> Result<ArchivePreviewView, CommandError> {
    archive_preview_at(&state, now())
}

pub(crate) fn archive_preview_at(
    state: &AppState,
    now: NaiveDateTime,
) -> Result<ArchivePreviewView, CommandError> {
    let config = state.lock();
    let target = target(&config)?;
    let vm = config.settings.virtual_midnight;
    let today = virtual_day(now, vm);
    let months = config.settings.archive_months;
    // Read afresh: what the cache holds may be older than the file.
    let log = read_log(&target.log).map_err(|error| read_error(&target.log, &error))?;
    let folder = target.dir.display().to_string();
    Ok(match archive_due(&log, archive_cutoff(today, months), vm) {
        Some(due) => ArchivePreviewView::Due {
            due: due.into(),
            folder,
        },
        None => ArchivePreviewView::NothingDue {
            oldest_kept: oldest_kept_month(today, months).into(),
            folder,
        },
    })
}

/// Moves the entries of the months that are due out of the log file, and reads
/// it again.
#[tauri::command(async)]
pub fn archive_old_entries(state: State<'_, AppState>) -> Result<ArchiveResultView, CommandError> {
    archive_old_entries_at(&state, now())
}

pub(crate) fn archive_old_entries_at(
    state: &AppState,
    now: NaiveDateTime,
) -> Result<ArchiveResultView, CommandError> {
    let config = state.lock();
    let target = target(&config)?;
    let vm = config.settings.virtual_midnight;
    let cutoff = archive_cutoff(virtual_day(now, vm), config.settings.archive_months);
    let outcome = archive_log(&target.log, &target.dir, cutoff, vm);
    // Whatever came of it, the cache is to show the file as it is now. If it
    // cannot be read, nothing stale stays: the next view reads it and says why.
    match read_log(&target.log) {
        Ok(log) => state.store_log(target.log.clone(), log),
        Err(error) => {
            log::warn!(
                "Could not read {} after archiving: {error}",
                target.log.display()
            );
            state.clear_cache();
        }
    }
    match outcome {
        // Nothing was old enough after all: the file changed since the preview.
        Ok(archived) => Ok(ArchiveResultView {
            months: archived.map_or(0, |archived| archived.months),
            entries: archived.map_or(0, |archived| archived.entries),
            folder: target.dir.display().to_string(),
        }),
        Err(error) => Err(archive_error(&target, error)),
    }
}

/// The failure to archive.
fn archive_error(target: &Target, error: ArchiveFileError) -> CommandError {
    let log = &target.log;
    let message = format!("Could not archive {}: {error}", log.display());
    let localized = match error {
        ArchiveFileError::Refused(ArchiveRefusal::Utf16) => {
            MessageView::new(Code::ArchiveRefusedUtf16).with_path(log.display())
        }
        ArchiveFileError::Refused(ArchiveRefusal::InvalidLines(diagnostics)) => {
            let lines: Vec<usize> = diagnostics
                .iter()
                .map(|diagnostic| diagnostic.line)
                .collect();
            MessageView::new(Code::ArchiveRefusedInvalid)
                .with_path(log.display())
                .with_value(line_numbers(&lines))
        }
        ArchiveFileError::Refused(ArchiveRefusal::Unsorted(lines)) => {
            MessageView::new(Code::ArchiveRefusedUnsorted)
                .with_path(log.display())
                .with_value(line_numbers(&lines))
        }
        ArchiveFileError::Overlap {
            file,
            latest,
            earliest_new,
        } => MessageView::new(Code::ArchiveOverlap)
            .with_path(file.display())
            .with_value(format!(
                "{} / {}",
                format_timestamp(latest),
                format_timestamp(earliest_new)
            )),
        ArchiveFileError::Changed => {
            MessageView::new(Code::ArchiveChanged).with_path(log.display())
        }
        ArchiveFileError::Interrupted { backup } => {
            MessageView::new(Code::ArchiveInterrupted).with_path(backup.display())
        }
        ArchiveFileError::Io(error) => io_error(&target.dir, &error),
    };
    CommandError::io(message, localized)
}

/// The line numbers as one text: the first ones, then an ellipsis if there are
/// more.
fn line_numbers(lines: &[usize]) -> String {
    let mut named: Vec<String> = lines
        .iter()
        .take(LINES_NAMED)
        .map(ToString::to_string)
        .collect();
    if lines.len() > LINES_NAMED {
        named.push("…".to_owned());
    }
    named.join(", ")
}

/// A failure to read or write in the archive folder `dir`.
fn io_error(dir: &Path, error: &(impl std::fmt::Display + ?Sized)) -> MessageView {
    MessageView::new(Code::ArchiveIo)
        .with_path(dir.display())
        .with_detail(error)
}

/// Removes the note of an interrupted archiving, once the user has dealt with
/// the log file. The backup stays.
#[tauri::command(async)]
pub fn dismiss_archive_interruption(state: State<'_, AppState>) -> Result<(), CommandError> {
    dismiss_interruption(&state)
}

pub(crate) fn dismiss_interruption(state: &AppState) -> Result<(), CommandError> {
    let config = state.lock();
    let target = target(&config)?;
    let failed = |error: io::Error| {
        CommandError::io(
            format!(
                "Could not dismiss the interrupted archiving in {}: {error}",
                target.dir.display()
            ),
            io_error(&target.dir, &error),
        )
    };
    // Only a note that needs the user is removed. Looking first also settles
    // what can be settled, and leaves the note of another log file alone.
    match recover_archiving(&target.log, &target.dir) {
        Ok(Recovery::NeedsUser { .. }) => {
            dismiss_interrupted_archiving(&target.dir).map_err(failed)
        }
        Ok(_) => Ok(()),
        Err(error) => Err(failed(error)),
    }
}

/// Opens the archive folder in the program the system uses for folders,
/// without waiting for that program.
#[tauri::command(async)]
pub fn open_archive_folder(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError> {
    // Only the settings are looked at, so the lock is not kept while another
    // program is started.
    let dir = target(&state.lock())?.dir;
    open_folder(&dir, |path| {
        #[cfg(target_os = "linux")]
        if let Some(result) = crate::linux_webkit::open_host_log(&path) {
            return result;
        }
        app.opener()
            .open_path(path, None::<&str>)
            .map_err(|error| error.to_string())
    })
}

/// Hands the folder at `dir` to `open`, if there is one.
pub(crate) fn open_folder(
    dir: &Path,
    open: impl FnOnce(String) -> Result<(), String>,
) -> Result<(), CommandError> {
    let failed = |why: String| {
        CommandError::io(
            format!("Could not open {}: {why}", dir.display()),
            io_error(dir, &why),
        )
    };
    if !dir.is_dir() {
        return Err(failed("the folder does not exist".to_owned()));
    }
    // The opener takes text, which must not stand for another folder.
    let text = dir
        .to_str()
        .ok_or_else(|| failed("the path is not valid Unicode".to_owned()))?;
    open(text.to_owned()).map_err(failed)
}

/// What an interrupted archiving of `log` has left: settles what can be
/// settled, as `timelog-file` describes. An archive folder that cannot be
/// used, or that cannot hold anything, has nothing to settle.
///
/// # Errors
///
/// The archive folder and the failure to look into it.
pub(crate) fn settle(config: &Config, log: &Path) -> Result<Recovery, (PathBuf, io::Error)> {
    let dir = match with_system_env(|env| resolve_archive_dir(&config.settings, log, env)) {
        Ok(dir) => dir,
        Err(error) => {
            // Nothing can have been left in a folder that cannot be named.
            // Appending and showing the log go on; archiving says what is wrong
            // with the folder when it is asked to run.
            log::warn!(
                "Not looking for an interrupted archiving, as the archive folder cannot be \
                 used: {}",
                folder_problem(error)
            );
            return Ok(Recovery::Clean);
        }
    };
    match recover_archiving(log, &dir) {
        // A file where the folder should be holds no marker.
        Err(error) if error.kind() == io::ErrorKind::NotADirectory => Ok(Recovery::Clean),
        result => result.map_err(|error| (dir, error)),
    }
}

/// Lets an entry be appended to `log` only if no interrupted archiving is left
/// that needs the user, once archiving is on. One that can be settled is, so a
/// rewrite that finished before the app stopped needs no attention.
///
/// # Errors
///
/// Fails, with nothing to be appended, if the archive folder cannot be looked
/// into or an interruption needs the user.
pub(crate) fn guard_append(config: &Config, log: &Path) -> Result<(), CommandError> {
    match settle(config, log) {
        Ok(Recovery::NeedsUser { backup }) => Err(CommandError::io(
            format!(
                "The entry was not added, because archiving was interrupted and the log file \
                 needs attention. A copy of it from before is at {}",
                backup.display()
            ),
            MessageView::new(Code::AppendArchiveInterrupted).with_path(backup.display()),
        )),
        Ok(_) => Ok(()),
        Err((dir, error)) => {
            let mut failure = read_error(&dir, &error);
            failure.message = format!("The entry was not added. {}", failure.message);
            Err(failure)
        }
    }
}

/// For the main window: settles what can be settled for `log` and gives the
/// backup if an interruption needs the user.
///
/// A failure to look is logged and shown as no interruption: appending, which
/// looks too, is where it is reported.
pub(crate) fn interrupted_backup(state: &AppState, config: &Config, log: &Path) -> Option<String> {
    match settle(config, log) {
        Ok(Recovery::NeedsUser { backup }) => Some(backup.display().to_string()),
        // The log file is not what the cache holds, if a rewrite was finished.
        Ok(Recovery::Finished) => {
            state.clear_cache();
            None
        }
        Ok(Recovery::Clean | Recovery::NotStarted) => None,
        Err((dir, error)) => {
            log::warn!(
                "Could not look for an interrupted archiving in {}: {error}",
                dir.display()
            );
            None
        }
    }
}

/// What archiving would move out of `log` as of `today`, by the valid entries.
pub(crate) fn due(config: &Config, log: &ParsedLog, today: NaiveDate) -> Option<ArchiveDueView> {
    let cutoff = archive_cutoff(today, config.settings.archive_months);
    archive_due(log, cutoff, config.settings.virtual_midnight).map(Into::into)
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::fs;
    use std::ops::Range;
    use std::path::{Path, PathBuf};

    use timelog_core::Settings;
    use timelog_file::{ARCHIVE_BACKUP_NAME, ARCHIVE_MARKER_NAME};

    use crate::state::Config;

    /// Settings naming `log_file`, with archiving on and the archive folder
    /// `archive_folder` if there is one, else the default one.
    pub fn config(log_file: PathBuf, archive_folder: Option<&Path>) -> Config {
        Config {
            settings: Settings {
                log_file: Some(log_file),
                archive: true,
                archive_folder: archive_folder.map(Path::to_path_buf),
                ..Settings::default()
            },
            settings_path: PathBuf::from("settings.toml"),
            settings_error: None,
            log_file_unknown: false,
            first_start: None,
        }
    }

    /// FNV-1a, 64 bits, as the marker holds it.
    fn checksum(bytes: &[u8]) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    /// Leaves `dir` as an archiving of `log` does that stopped at the rewrite:
    /// the backup `backup` and the marker for the cut `cut` of it.
    pub fn leave_interrupted(dir: &Path, log: &Path, backup: &[u8], cut: Range<usize>) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(ARCHIVE_BACKUP_NAME), backup).unwrap();
        fs::write(
            dir.join(ARCHIVE_MARKER_NAME),
            format!(
                "log={}\ncut-start={}\ncut-end={}\nchecksum={}\n",
                log.display(),
                cut.start,
                cut.end,
                checksum(backup)
            ),
        )
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;
    use timelog_file::{ARCHIVE_BACKUP_NAME, ARCHIVE_MARKER_NAME};

    use super::test_support::{config, leave_interrupted};
    use super::*;
    use crate::dto::{CommandErrorKind, YearMonthView};

    /// An entry of every month the tests care about, with a kept October.
    const LOG: &str = "2026-08-03 08:00: arrived\n2026-08-03 09:00: August job\n\
                       2026-09-01 08:00: arrived\n2026-09-01 09:00: September job\n\
                       2026-10-01 08:00: arrived\n2026-10-01 09:00: October job\n";

    /// Noon on 8 December 2026: with two months kept, October stays.
    fn dec_8() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 8)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
    }

    /// A temporary directory holding [`LOG`], and the state for it.
    fn setup() -> (TempDir, PathBuf, AppState) {
        let directory = TempDir::new().unwrap();
        let log = directory.path().join("timelog.txt");
        fs::write(&log, LOG).unwrap();
        let state = AppState::new(config(log.clone(), None));
        (directory, log, state)
    }

    /// Where the lines of August end: what archiving cuts with the default
    /// settings of the tests, if only August is old.
    fn august() -> usize {
        LOG.find("2026-09-01").unwrap()
    }

    fn month(year: i32, month: u32) -> YearMonthView {
        YearMonthView { year, month }
    }

    #[test]
    fn preview_names_folder_and_due_months() {
        let (directory, _log, state) = setup();
        let folder = directory.path().join("archive").display().to_string();
        assert_eq!(
            archive_preview_at(&state, dec_8()).unwrap(),
            ArchivePreviewView::Due {
                due: ArchiveDueView {
                    first: month(2026, 8),
                    last: month(2026, 9),
                    entries: 4
                },
                folder,
            }
        );
        // Looking does not create the folder.
        assert!(!directory.path().join("archive").exists());
    }

    #[test]
    fn preview_names_the_oldest_kept_month_when_nothing_is_due() {
        let (directory, _log, state) = setup();
        // In mid-October, with two months kept, August is the oldest to stay.
        let now = NaiveDate::from_ymd_opt(2026, 10, 15)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        assert_eq!(
            archive_preview_at(&state, now).unwrap(),
            ArchivePreviewView::NothingDue {
                oldest_kept: month(2026, 8),
                folder: directory.path().join("archive").display().to_string(),
            }
        );
    }

    #[test]
    fn preview_reads_the_file_afresh() {
        let (_directory, log, state) = setup();
        // The cache holds the log as it is now.
        state.store_log(log.clone(), timelog_file::read_log(&log).unwrap());
        fs::write(&log, "2026-10-01 08:00: arrived\n").unwrap();
        assert!(matches!(
            archive_preview_at(&state, dec_8()).unwrap(),
            ArchivePreviewView::NothingDue { .. }
        ));
    }

    #[test]
    fn the_cutoff_follows_the_virtual_day() {
        let (directory, _log, state) = setup();
        state.lock().settings.archive_months = 3;
        // 01:30 on 1 January, before the virtual midnight of 02:00, still is 31
        // December: the cutoff is 1 September and only August is due. By the
        // calendar day it would be 1 October, and September would be due too.
        let early = NaiveDate::from_ymd_opt(2027, 1, 1)
            .unwrap()
            .and_hms_opt(1, 30, 0)
            .unwrap();
        assert_eq!(
            archive_preview_at(&state, early).unwrap(),
            ArchivePreviewView::Due {
                due: ArchiveDueView {
                    first: month(2026, 8),
                    last: month(2026, 8),
                    entries: 2
                },
                folder: directory.path().join("archive").display().to_string(),
            }
        );
    }

    #[test]
    fn archive_command_moves_entries_and_refreshes_cache() {
        let (directory, log, state) = setup();
        // What the cache knows before.
        state.store_log(log.clone(), timelog_file::read_log(&log).unwrap());
        let candidates = |state: &AppState| {
            state
                .with_log(&log, |cache| cache.completion.candidates().to_vec())
                .unwrap()
        };
        assert!(candidates(&state).contains(&"August job".to_owned()));

        let result = archive_old_entries_at(&state, dec_8()).unwrap();

        let archive = directory.path().join("archive");
        assert_eq!(
            result,
            ArchiveResultView {
                months: 2,
                entries: 4,
                folder: archive.display().to_string()
            }
        );
        assert_eq!(
            fs::read_to_string(archive.join("2026/timelog_2026-08.txt")).unwrap(),
            "2026-08-03 08:00: arrived\n2026-08-03 09:00: August job\n"
        );
        assert_eq!(
            fs::read_to_string(&log).unwrap(),
            "2026-10-01 08:00: arrived\n2026-10-01 09:00: October job\n"
        );
        assert!(!archive.join(ARCHIVE_BACKUP_NAME).exists());
        assert!(!archive.join(ARCHIVE_MARKER_NAME).exists());
        // The suggestions no longer offer text that is only in the archive.
        let candidates = candidates(&state);
        assert!(
            !candidates.contains(&"August job".to_owned()),
            "{candidates:?}"
        );
        assert!(candidates.contains(&"October job".to_owned()));
        // Nothing more is due.
        assert!(matches!(
            archive_preview_at(&state, dec_8()).unwrap(),
            ArchivePreviewView::NothingDue { .. }
        ));
    }

    #[test]
    fn nothing_due_archives_nothing() {
        let (directory, log, state) = setup();
        fs::write(&log, "2026-11-01 08:00: arrived\n").unwrap();
        let result = archive_old_entries_at(&state, dec_8()).unwrap();
        assert_eq!((result.months, result.entries), (0, 0));
        assert_eq!(
            fs::read_to_string(&log).unwrap(),
            "2026-11-01 08:00: arrived\n"
        );
        assert!(!directory.path().join("archive").exists());
    }

    #[test]
    fn the_folder_of_the_settings_is_used() {
        let (directory, _log, state) = setup();
        let folder = directory.path().join("old-months");
        state.lock().settings.archive_folder = Some(folder.clone());
        archive_old_entries_at(&state, dec_8()).unwrap();
        assert!(folder.join("2026/timelog_2026-09.txt").is_file());
        assert!(!directory.path().join("archive").exists());
    }

    #[test]
    fn the_commands_fail_while_archiving_is_off() {
        let (directory, log, state) = setup();
        state.lock().settings.archive = false;
        for error in [
            archive_preview_at(&state, dec_8()).unwrap_err(),
            archive_old_entries_at(&state, dec_8()).unwrap_err(),
            dismiss_interruption(&state).unwrap_err(),
        ] {
            assert_eq!(error.localized.code, Code::ArchiveDisabled);
            assert_eq!(error.kind, CommandErrorKind::Io);
        }
        assert_eq!(fs::read_to_string(log).unwrap(), LOG);
        assert!(!directory.path().join("archive").exists());
    }

    #[test]
    fn the_commands_fail_while_the_log_file_is_unknown() {
        let (directory, log, state) = setup();
        state.lock().log_file_unknown = true;
        for error in [
            archive_preview_at(&state, dec_8()).unwrap_err(),
            archive_old_entries_at(&state, dec_8()).unwrap_err(),
            dismiss_interruption(&state).unwrap_err(),
        ] {
            assert_eq!(error.localized.code, Code::AppendBlocked);
        }
        assert_eq!(fs::read_to_string(log).unwrap(), LOG);
        assert!(!directory.path().join("archive").exists());
    }

    #[test]
    fn an_unusable_folder_is_named_with_the_value_of_the_settings() {
        let (directory, log, state) = setup();
        for (folder, why) in [
            ("relative/folder", "absolute"),
            ("/a\tb", "control characters"),
        ] {
            state.lock().settings.archive_folder = Some(folder.into());
            for error in [
                archive_preview_at(&state, dec_8()).unwrap_err(),
                archive_old_entries_at(&state, dec_8()).unwrap_err(),
                dismiss_interruption(&state).unwrap_err(),
            ] {
                assert_eq!(error.localized.code, Code::ArchiveFolderInvalid);
                assert_eq!(error.localized.value.as_deref(), Some(folder));
                assert!(error.message.contains(why), "{}", error.message);
                assert_eq!(error.localized.detail, None);
            }
        }
        assert_eq!(fs::read_to_string(log).unwrap(), LOG);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }

    #[test]
    fn archive_errors_are_localized() {
        let (directory, log, state) = setup();
        let archive = directory.path().join("archive");

        // An existing month file that is not older than what is to be added.
        let existing = archive.join("2026").join("timelog_2026-09.txt");
        fs::create_dir_all(existing.parent().unwrap()).unwrap();
        fs::write(&existing, "2026-09-20 10:00: late\n").unwrap();
        let error = archive_old_entries_at(&state, dec_8()).unwrap_err();
        assert_eq!(error.kind, CommandErrorKind::Io);
        assert_eq!(error.localized.code, Code::ArchiveOverlap);
        assert_eq!(error.localized.path.as_deref(), existing.to_str());
        assert_eq!(
            error.localized.value.as_deref(),
            Some("2026-09-20 10:00 / 2026-09-01 08:00")
        );
        assert!(
            error.message.contains("timelog_2026-09.txt"),
            "{}",
            error.message
        );
        assert_eq!(fs::read_to_string(&log).unwrap(), LOG);
        assert_eq!(
            fs::read_to_string(&existing).unwrap(),
            "2026-09-20 10:00: late\n"
        );
        fs::remove_dir_all(&archive).unwrap();

        // Entries that are out of order across the months.
        fs::write(
            &log,
            "2026-09-01 08:00: a\n2026-10-02 08:00: b\n2026-08-01 08:00: c\n",
        )
        .unwrap();
        let error = archive_old_entries_at(&state, dec_8()).unwrap_err();
        assert_eq!(error.localized.code, Code::ArchiveRefusedUnsorted);
        assert_eq!(error.localized.path.as_deref(), log.to_str());
        assert_eq!(error.localized.value.as_deref(), Some("3"));

        // A line that is no entry among those to archive.
        fs::write(&log, "2026-09-01 08:00: a\nnonsense\n2026-09-02 08:00: b\n").unwrap();
        let error = archive_old_entries_at(&state, dec_8()).unwrap_err();
        assert_eq!(error.localized.code, Code::ArchiveRefusedInvalid);
        assert_eq!(error.localized.value.as_deref(), Some("2"));

        // UTF-16 text.
        fs::write(&log, b"\xFF\xFEa\0").unwrap();
        let error = archive_old_entries_at(&state, dec_8()).unwrap_err();
        assert_eq!(error.localized.code, Code::ArchiveRefusedUtf16);
        assert_eq!(error.localized.path.as_deref(), log.to_str());
        assert_eq!(fs::read(&log).unwrap(), b"\xFF\xFEa\0");
        assert!(!archive.exists());
    }

    #[test]
    fn the_other_failures_have_their_own_codes() {
        let target = Target {
            log: PathBuf::from("/l/timelog.txt"),
            dir: PathBuf::from("/l/archive"),
        };
        let error = archive_error(&target, ArchiveFileError::Changed);
        assert_eq!(error.localized.code, Code::ArchiveChanged);
        assert_eq!(error.localized.path.as_deref(), Some("/l/timelog.txt"));

        let backup = PathBuf::from("/l/archive/timelog-backup.txt");
        let error = archive_error(&target, ArchiveFileError::Interrupted { backup });
        assert_eq!(error.localized.code, Code::ArchiveInterrupted);
        assert_eq!(
            error.localized.path.as_deref(),
            Some("/l/archive/timelog-backup.txt")
        );
        assert!(
            error.message.contains("timelog-backup.txt"),
            "{}",
            error.message
        );

        let denied = io::Error::new(io::ErrorKind::PermissionDenied, "denied");
        let error = archive_error(&target, ArchiveFileError::Io(denied));
        assert_eq!(error.localized.code, Code::ArchiveIo);
        assert_eq!(error.localized.path.as_deref(), Some("/l/archive"));
        assert_eq!(error.localized.detail.as_deref(), Some("denied"));
        assert!(error.message.contains("denied"), "{}", error.message);
    }

    #[test]
    fn many_line_numbers_are_cut_short() {
        assert_eq!(line_numbers(&[3]), "3");
        let lines: Vec<usize> = (1..=LINES_NAMED + 5).collect();
        let text = line_numbers(&lines);
        assert!(text.starts_with("1, 2, 3, "), "{text}");
        assert!(text.ends_with(&format!("{LINES_NAMED}, …")), "{text}");
        assert_eq!(line_numbers(&lines[..LINES_NAMED]).matches(',').count(), 19);
    }

    #[test]
    fn the_marker_of_another_log_file_is_an_io_failure_with_its_reason() {
        let (directory, log, state) = setup();
        let archive = directory.path().join("archive");
        leave_interrupted(&archive, Path::new("/elsewhere/timelog.txt"), b"x\n", 0..1);
        let error = archive_old_entries_at(&state, dec_8()).unwrap_err();
        assert_eq!(error.localized.code, Code::ArchiveIo);
        assert!(error.localized.detail.unwrap().contains("another log file"));
        assert_eq!(fs::read_to_string(log).unwrap(), LOG);
        assert!(archive.join(ARCHIVE_MARKER_NAME).exists());
        assert!(archive.join(ARCHIVE_BACKUP_NAME).exists());
    }

    #[test]
    fn an_interruption_that_needs_the_user_stops_archiving() {
        let (directory, log, state) = setup();
        let archive = directory.path().join("archive");
        // The log was truncated and the rewrite never came.
        leave_interrupted(&archive, &log, LOG.as_bytes(), 0..august());
        fs::write(&log, "").unwrap();
        let error = archive_old_entries_at(&state, dec_8()).unwrap_err();
        assert_eq!(error.localized.code, Code::ArchiveInterrupted);
        assert_eq!(
            error.localized.path.as_deref(),
            archive.join(ARCHIVE_BACKUP_NAME).to_str()
        );
        assert_eq!(fs::read_to_string(log).unwrap(), "");
    }

    #[test]
    fn dismissing_removes_the_marker_and_keeps_the_backup() {
        let (directory, log, state) = setup();
        let archive = directory.path().join("archive");
        leave_interrupted(&archive, &log, LOG.as_bytes(), 0..august());
        fs::write(&log, "something else\n").unwrap();

        dismiss_interruption(&state).unwrap();

        assert!(!archive.join(ARCHIVE_MARKER_NAME).exists());
        assert_eq!(
            fs::read(archive.join(ARCHIVE_BACKUP_NAME)).unwrap(),
            LOG.as_bytes()
        );
        assert_eq!(fs::read_to_string(log).unwrap(), "something else\n");
        // Nothing left to dismiss is no failure.
        dismiss_interruption(&state).unwrap();
    }

    #[test]
    fn dismissing_leaves_the_marker_of_another_log_file_alone() {
        let (directory, _log, state) = setup();
        let archive = directory.path().join("archive");
        leave_interrupted(&archive, Path::new("/elsewhere/timelog.txt"), b"x\n", 0..1);
        dismiss_interruption(&state).unwrap();
        assert!(archive.join(ARCHIVE_MARKER_NAME).exists());
    }

    #[test]
    fn dismissing_a_rewrite_that_can_be_settled_settles_it() {
        let (directory, log, state) = setup();
        let archive = directory.path().join("archive");
        // The rewrite is done: the log equals the backup without the cut.
        leave_interrupted(&archive, &log, LOG.as_bytes(), 0..august());
        fs::write(&log, &LOG[august()..]).unwrap();
        dismiss_interruption(&state).unwrap();
        assert!(!archive.join(ARCHIVE_MARKER_NAME).exists());
        assert!(!archive.join(ARCHIVE_BACKUP_NAME).exists());
        assert_eq!(fs::read_to_string(log).unwrap(), &LOG[august()..]);
    }

    #[test]
    fn the_archive_folder_is_opened_by_its_path() {
        let directory = TempDir::new().unwrap();
        let mut opened = None;
        open_folder(directory.path(), |given| {
            opened = Some(given);
            Ok(())
        })
        .unwrap();
        assert_eq!(opened.as_deref(), directory.path().to_str());
    }

    #[test]
    fn a_missing_archive_folder_is_not_opened() {
        let directory = TempDir::new().unwrap();
        let dir = directory.path().join("archive");
        let error = open_folder(&dir, |_| panic!("asked to open it")).unwrap_err();
        assert_eq!(error.localized.code, Code::ArchiveIo);
        assert_eq!(error.localized.path.as_deref(), dir.to_str());
        assert!(!dir.exists());

        let error = open_folder(directory.path(), |_| Err("no program".into())).unwrap_err();
        assert_eq!(error.localized.detail.as_deref(), Some("no program"));
    }
}
