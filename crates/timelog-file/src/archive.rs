//! Moving old months out of the log file into archive files.
//!
//! This is the one place where the log file is shortened instead of only
//! appended to. It follows the design in
//! [docs/superpowers/specs/2026-12-08-archive-design.md](../../../docs/superpowers/specs/2026-12-08-archive-design.md);
//! the steps of [`archive_log`] are numbered as there:
//!
//! 1. Read the log and choose what to archive (`timelog-core`).
//! 2. Write a full backup copy of it into the archive folder.
//! 3. Check every month file, then append the months to them.
//! 4. Write a marker holding the cut and a checksum of the backup.
//! 5. Read the log again; if it differs at all, undo the bookkeeping and stop.
//! 6. Rewrite the log in place: open it, truncate it, write what remains in
//!    one `write_all`, sync. The log is never replaced by renaming, so links,
//!    permissions and other programs holding it open keep working.
//! 7. Remove the marker, then the backup.
//!
//! Until step 6, a failure leaves the log untouched. A failure in step 6 may
//! leave it truncated or half written; marker and backup then stay, and
//! [`recover_archiving`] decides from them what happened. The backup and the
//! marker are only deleted once it is established that the log is fine.

use std::error::Error;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use timelog_core::{
    ArchiveMonth, ArchiveRefusal, LineEnding, YearMonth, format_timestamp, parse_log, plan_archive,
    platform_line_ending,
};

use crate::read_bytes;

/// The name of the temporary copy of the log in the archive folder.
pub const ARCHIVE_BACKUP_NAME: &str = "timelog-backup.txt";
/// The name of the marker that says the log is being rewritten.
pub const ARCHIVE_MARKER_NAME: &str = "archiving-in-progress";

/// The file that holds the entries of `month`:
/// `<dir>/<YYYY>/timelog_<YYYY>-<MM>.txt`.
pub fn archive_file_path(dir: &Path, month: YearMonth) -> PathBuf {
    dir.join(format!("{:04}", month.year))
        .join(format!("timelog_{:04}-{:02}.txt", month.year, month.month))
}

/// What an archive run moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Archived {
    /// How many months went to archive files (including those already there).
    pub months: usize,
    /// How many entries were removed from the log.
    pub entries: usize,
}

/// Why archiving did not complete.
#[derive(Debug)]
pub enum ArchiveFileError {
    /// The log or an archive file cannot be archived as it is; nothing was
    /// written.
    Refused(ArchiveRefusal),
    /// The existing archive file already holds entries that are not earlier
    /// than the ones to add; nothing was written.
    Overlap {
        /// The archive file.
        file: PathBuf,
        /// The latest entry in it.
        latest: NaiveDateTime,
        /// The earliest entry that was to be added.
        earliest_new: NaiveDateTime,
    },
    /// The log changed while archiving; it was not shortened. The archive
    /// files already hold the months, which the next run recognises.
    Changed,
    /// An earlier archiving was interrupted in a way only the user can resolve
    /// (see [`Recovery::NeedsUser`]), or rewriting the log failed in such a
    /// way now. Nothing more was changed; the backup is where it says.
    Interrupted {
        /// The backup of the log made before the interrupted rewrite.
        backup: PathBuf,
    },
    /// Reading or writing failed. Unless the error comes from the rewrite
    /// itself, the log was not changed.
    Io(io::Error),
}

impl fmt::Display for ArchiveFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(ArchiveRefusal::Utf16) => f.write_str(
                "the file is UTF-16 text (it starts with a UTF-16 byte order mark), \
                 but archiving only works with UTF-8 text",
            ),
            Self::Refused(ArchiveRefusal::InvalidLines(lines)) => {
                let numbers: Vec<usize> = lines.iter().map(|d| d.line).collect();
                write!(
                    f,
                    "lines that are not entries lie among the entries to archive, at {}",
                    line_list(&numbers)
                )
            }
            Self::Refused(ArchiveRefusal::Unsorted(lines)) => write!(
                f,
                "entries are out of order across months, at {}",
                line_list(lines)
            ),
            Self::Overlap {
                file,
                latest,
                earliest_new,
            } => write!(
                f,
                "the archive file {} already holds an entry from {}, which is not earlier \
                 than the earliest entry to add, from {}",
                file.display(),
                format_timestamp(*latest),
                format_timestamp(*earliest_new)
            ),
            Self::Changed => {
                f.write_str("the log file changed while archiving; it was not shortened")
            }
            Self::Interrupted { backup } => write!(
                f,
                "archiving was interrupted and the log file needs attention; \
                 a copy of it from before is at {}",
                backup.display()
            ),
            Self::Io(error) => error.fmt(f),
        }
    }
}

/// The line numbers as text, like "line 3" or "lines 3, 5".
fn line_list(lines: &[usize]) -> String {
    let numbers: Vec<String> = lines.iter().map(ToString::to_string).collect();
    let word = if lines.len() == 1 { "line" } else { "lines" };
    format!("{word} {}", numbers.join(", "))
}

// No `source`: the message of the cause already is the message of this error.
impl Error for ArchiveFileError {}

impl From<io::Error> for ArchiveFileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Moves all entries of complete months before `cutoff` out of the log file at
/// `log` into the month files below `dir`, and removes them from the log.
///
/// `cutoff` is the first day that stays, `vm` the virtual midnight (see
/// [`plan_archive`] for how entries are chosen). `Ok(None)` if nothing is old
/// enough; nothing, not even the folder, is created then. An interrupted
/// earlier run is looked at first (see [`recover_archiving`]).
///
/// # Errors
///
/// [`ArchiveFileError::Refused`] and [`ArchiveFileError::Overlap`] before
/// anything was written, [`ArchiveFileError::Changed`] if the log changed
/// meanwhile, [`ArchiveFileError::Interrupted`] if the user must look at an
/// interrupted rewrite, [`ArchiveFileError::Io`] for I/O errors, with the log
/// untouched unless rewriting itself failed and recovery restored it.
pub fn archive_log(
    log: &Path,
    dir: &Path,
    cutoff: NaiveDate,
    vm: NaiveTime,
) -> Result<Option<Archived>, ArchiveFileError> {
    archive_log_with(log, dir, cutoff, vm, || (), || ())
}

/// [`archive_log`], calling `before_reread` right before step 5 and
/// `before_rewrite` between step 5 and the opening of the log for step 6, so
/// tests can change the log at those moments.
pub(crate) fn archive_log_with(
    log: &Path,
    dir: &Path,
    cutoff: NaiveDate,
    vm: NaiveTime,
    before_reread: impl FnOnce(),
    before_rewrite: impl FnOnce(),
) -> Result<Option<Archived>, ArchiveFileError> {
    if let Recovery::NeedsUser { backup } = recover_archiving(log, dir)? {
        return Err(ArchiveFileError::Interrupted { backup });
    }
    // Recovery removes the marker of a finished or never started rewrite of this
    // log. One that is still there belongs to another log: its backup is what
    // the user needs to recover that log, so nothing is touched.
    let foreign_marker = dir.join(ARCHIVE_MARKER_NAME);
    match fs::symlink_metadata(&foreign_marker) {
        Ok(_) => {
            return Err(io::Error::other(format!(
                "the archive folder holds the marker {}, which belongs to an unfinished \
                 archiving of another log file in the same archive folder; \
                 nothing was changed",
                foreign_marker.display()
            ))
            .into());
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    // Step 1.
    let bytes = read_bytes(log)?;
    let Some(plan) = plan_archive(&bytes, cutoff, vm).map_err(ArchiveFileError::Refused)? else {
        return Ok(None);
    };
    let log_text = marker_log_text(log)?;
    let backup_path = dir.join(ARCHIVE_BACKUP_NAME);
    let marker_path = dir.join(ARCHIVE_MARKER_NAME);
    if log == backup_path || log == marker_path {
        return Err(invalid_input("the log file is one of the files archiving writes").into());
    }
    refuse_aliases(log, dir, &plan.months)?;
    let ending = parse_log(&bytes)
        .line_ending
        .unwrap_or_else(platform_line_ending);

    // Step 2.
    fs::create_dir_all(dir)?;
    if let Err(error) = write_file_replacing(dir, ARCHIVE_BACKUP_NAME, &bytes) {
        let _ = fs::remove_file(&backup_path);
        return Err(error.into());
    }

    // Step 3: all checks before the first write.
    let writes = match month_writes(&bytes, &plan.months, dir, log, ending) {
        Ok(writes) => writes,
        Err(error) => {
            let _ = fs::remove_file(&backup_path);
            return Err(error);
        }
    };
    for (path, data) in &writes {
        if let Err(error) = append_synced(path, data) {
            // The log is untouched; months written so far are recognised later.
            let _ = fs::remove_file(&backup_path);
            return Err(error.into());
        }
    }
    sync_dir(dir);

    // Step 4.
    let marker = format!(
        "log={log_text}\ncut-start={}\ncut-end={}\nchecksum={}\n",
        plan.cut.start,
        plan.cut.end,
        checksum(&bytes)
    );
    if let Err(error) = write_file_replacing(dir, ARCHIVE_MARKER_NAME, marker.as_bytes()) {
        // No marker (or the one of another log) is in place: remove the backup only.
        let _ = fs::remove_file(&backup_path);
        return Err(error.into());
    }

    // Step 5.
    before_reread();
    match read_bytes(log) {
        Ok(again) if again == bytes => {}
        Ok(_) => {
            remove_marker_and_backup(dir);
            return Err(ArchiveFileError::Changed);
        }
        Err(error) => {
            remove_marker_and_backup(dir);
            return Err(error.into());
        }
    }

    before_rewrite();

    // Step 6. Open for reading as well, to look at the file once more through
    // the very handle that truncates it.
    let mut file = match OpenOptions::new().read(true).write(true).open(log) {
        Ok(file) => file,
        Err(error) => {
            remove_marker_and_backup(dir);
            return Err(error.into());
        }
    };
    let mut current = Vec::with_capacity(bytes.len());
    match file.read_to_end(&mut current) {
        Ok(_) if current == bytes => {}
        Ok(_) => {
            drop(file);
            remove_marker_and_backup(dir);
            return Err(ArchiveFileError::Changed);
        }
        Err(error) => {
            drop(file);
            remove_marker_and_backup(dir);
            return Err(error.into());
        }
    }
    let remainder = [&bytes[..plan.cut.start], &bytes[plan.cut.end..]].concat();
    if let Err(error) = rewrite_in_place(&mut file, &remainder) {
        drop(file);
        return Err(after_failed_rewrite(log, dir, error));
    }
    drop(file);

    // Step 7: errors are ignored. A leftover marker is resolved by the next
    // recovery, a leftover backup is replaced by the next archiving.
    remove_marker_and_backup(dir);
    Ok(Some(Archived {
        months: plan.months.len(),
        entries: plan.months.iter().map(|month| month.entries).sum(),
    }))
}

/// Refuses if the log, reached through links, is one of the files archiving
/// writes: the backup, the marker, their temporary files or a month file. The
/// textual comparison of paths cannot see that.
fn refuse_aliases(log: &Path, dir: &Path, months: &[ArchiveMonth]) -> io::Result<()> {
    // Without the folder, nothing in it can be the log.
    let (Ok(canonical_dir), Ok(canonical_log)) = (fs::canonicalize(dir), fs::canonicalize(log))
    else {
        return Ok(());
    };
    let mut candidates: Vec<PathBuf> = [
        ARCHIVE_BACKUP_NAME,
        ARCHIVE_MARKER_NAME,
        ".timelog-backup.txt.tmp",
        ".archiving-in-progress.tmp",
    ]
    .iter()
    .flat_map(|name| [dir.join(name), canonical_dir.join(name)])
    .collect();
    for month in months {
        candidates.push(archive_file_path(dir, month.month));
        candidates.push(archive_file_path(&canonical_dir, month.month));
    }
    for candidate in candidates {
        // A candidate that exists may itself be a link to the log.
        let same = candidate == canonical_log
            || fs::canonicalize(&candidate).is_ok_and(|real| real == canonical_log);
        if same {
            return Err(invalid_input(
                "the log file is, through a link, one of the files archiving writes",
            ));
        }
    }
    Ok(())
}

/// Replaces the contents of `file`, which was read to its end, with `data`.
fn rewrite_in_place(file: &mut File, data: &[u8]) -> io::Result<()> {
    file.set_len(0)?;
    // The position is still where reading stopped; writing there would leave a
    // hole of zeros at the start.
    file.seek(SeekFrom::Start(0))?;
    file.write_all(data)?;
    file.sync_all()
}

/// Decides what to report after rewriting the log failed. The recovery looks
/// at what the log is now and either cleans up or keeps everything.
fn after_failed_rewrite(log: &Path, dir: &Path, error: io::Error) -> ArchiveFileError {
    match recover_archiving(log, dir) {
        Ok(Recovery::NeedsUser { backup }) => ArchiveFileError::Interrupted { backup },
        Ok(Recovery::Finished | Recovery::NotStarted | Recovery::Clean) => {
            ArchiveFileError::Io(error)
        }
        // The state of the log is not known: leave marker and backup alone.
        Err(_) => ArchiveFileError::Interrupted {
            backup: dir.join(ARCHIVE_BACKUP_NAME),
        },
    }
}

/// The log path as it goes into the marker.
fn marker_log_text(log: &Path) -> io::Result<&str> {
    match log.to_str() {
        Some(text) if !text.contains(['\n', '\r']) => Ok(text),
        Some(_) => Err(invalid_input(
            "the log file path contains a line break, which archiving cannot record",
        )),
        None => Err(invalid_input(
            "the log file path is not valid UTF-8, which archiving cannot record",
        )),
    }
}

fn invalid_input(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// Checks all months against their files and returns what to append where,
/// without writing anything. Months whose lines are already there are left out.
fn month_writes(
    bytes: &[u8],
    months: &[ArchiveMonth],
    dir: &Path,
    log: &Path,
    ending: LineEnding,
) -> Result<Vec<(PathBuf, Vec<u8>)>, ArchiveFileError> {
    let mut writes = Vec::new();
    for month in months {
        let path = archive_file_path(dir, month.month);
        if path == log {
            return Err(invalid_input("the log file is one of the archive files").into());
        }
        let existing = match fs::read(&path) {
            Ok(existing) => Some(existing),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        if let Some(data) = month_data(&bytes[month.range.clone()], month, &path, existing, ending)?
        {
            writes.push((path, data));
        }
    }
    Ok(writes)
}

/// What to append to the file of one month, `None` if the lines are there.
fn month_data(
    lines: &[u8],
    month: &ArchiveMonth,
    path: &Path,
    existing: Option<Vec<u8>>,
    ending: LineEnding,
) -> Result<Option<Vec<u8>>, ArchiveFileError> {
    // The month's lines, with a terminator for an unterminated last line.
    let mut data = lines.to_vec();
    if parse_log(lines).needs_newline_before_append {
        data.extend_from_slice(ending.as_str().as_bytes());
    }
    let Some(existing) = existing else {
        return Ok(Some(data));
    };
    if existing.starts_with(&[0xFF, 0xFE]) || existing.starts_with(&[0xFE, 0xFF]) {
        return Err(ArchiveFileError::Refused(ArchiveRefusal::Utf16));
    }
    // A previous attempt got this far, perhaps without the last terminator.
    let without_terminator = data
        .strip_suffix(b"\r\n")
        .or_else(|| data.strip_suffix(b"\n"))
        .or_else(|| data.strip_suffix(b"\r"))
        .unwrap_or(&data);
    if ends_with_lines(&existing, &data) || ends_with_lines(&existing, without_terminator) {
        return Ok(None);
    }
    let parsed = parse_log(&existing);
    if let Some(latest) = parsed.last_entry()
        && latest.timestamp >= month.earliest
    {
        return Err(ArchiveFileError::Overlap {
            file: path.to_path_buf(),
            latest: latest.timestamp,
            earliest_new: month.earliest,
        });
    }
    let mut out = Vec::new();
    if parsed.needs_newline_before_append {
        out.extend_from_slice(parsed.line_ending.unwrap_or(ending).as_str().as_bytes());
    }
    out.extend_from_slice(&data);
    Ok(Some(out))
}

/// Whether `existing` ends with `suffix`, which then starts a line. Where
/// it does not, it only looks alike; a false "no" is safe, a false "yes" would
/// lose entries.
fn ends_with_lines(existing: &[u8], suffix: &[u8]) -> bool {
    if suffix.is_empty() || !existing.ends_with(suffix) {
        return false;
    }
    let start = existing.len() - suffix.len();
    start == 0 || matches!(existing[start - 1], b'\n' | b'\r')
}

/// Appends `data` to the file at `path`, creating it and its folders, and syncs.
fn append_synced(path: &Path, data: &[u8]) -> io::Result<()> {
    let folder = path.parent();
    if let Some(folder) = folder {
        fs::create_dir_all(folder)?;
    }
    let mut file = OpenOptions::new().append(true).create(true).open(path)?;
    file.write_all(data)?;
    file.sync_all()?;
    if let Some(folder) = folder {
        sync_dir(folder);
    }
    Ok(())
}

/// Writes `data` to `<dir>/<name>`, replacing a file of that name: through a
/// temporary file in `dir`, synced, then renamed.
fn write_file_replacing(dir: &Path, name: &str, data: &[u8]) -> io::Result<()> {
    let temporary = dir.join(format!(".{name}.tmp"));
    let result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(data)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, dir.join(name))
    })();
    match result {
        Ok(()) => sync_dir(dir),
        Err(_) => {
            let _ = fs::remove_file(&temporary);
        }
    }
    result
}

/// Makes the entries of a folder durable, as far as the system lets us.
fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(folder) = File::open(dir) {
        let _ = folder.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

/// Removes a file; a missing one is as good.
fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Removes the marker, then the backup, as best it can. The backup stays if
/// the marker does: a marker without its backup would need the user.
fn remove_marker_and_backup(dir: &Path) {
    if remove_if_exists(&dir.join(ARCHIVE_MARKER_NAME)).is_ok() {
        let _ = remove_if_exists(&dir.join(ARCHIVE_BACKUP_NAME));
    }
}

/// What [`recover_archiving`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recovery {
    /// There is no marker for this log; nothing to do.
    Clean,
    /// An interrupted run had rewritten the log; marker and backup are removed.
    Finished,
    /// An interrupted run never started to rewrite the log; marker and backup
    /// are removed.
    NotStarted,
    /// The log, the backup or the marker is in a state only the user can
    /// resolve. Nothing was changed; the backup (if there is one) is kept.
    NeedsUser {
        /// Where the backup is, or would be.
        backup: PathBuf,
    },
}

/// Looks for the marker of an interrupted rewrite of the log file at `log` in
/// the archive folder `dir`, and settles what can be settled.
///
/// The log is compared with the backup the marker belongs to: if it equals
/// the backup without the cut, the rewrite was done; if it equals the backup,
/// it never started. Either way marker and backup are removed. In any other
/// case, and if the marker is malformed or the backup is missing or does not
/// match its checksum, nothing is changed and the user has to decide
/// ([`Recovery::NeedsUser`]). A marker written for another log file (paths
/// are the same if equal or if they resolve to the same file) is none of this
/// call's business ([`Recovery::Clean`]); it stays, and [`archive_log`] refuses
/// to touch the folder while it is there.
///
/// # Errors
///
/// Fails if a file cannot be read or the marker cannot be removed. Nothing
/// that could lose data is done then.
pub fn recover_archiving(log: &Path, dir: &Path) -> io::Result<Recovery> {
    let marker_path = dir.join(ARCHIVE_MARKER_NAME);
    let backup_path = dir.join(ARCHIVE_BACKUP_NAME);
    let marker_bytes = match fs::read(&marker_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Recovery::Clean),
        Err(error) => return Err(error),
    };
    let needs_user = Ok(Recovery::NeedsUser {
        backup: backup_path.clone(),
    });
    // No marker can have been written for a path that is not valid text.
    let Some(log_text) = log.to_str() else {
        return Ok(Recovery::Clean);
    };
    let marker = match read_marker(&marker_bytes, log_text) {
        MarkerState::Foreign => return Ok(Recovery::Clean),
        MarkerState::Malformed => return needs_user,
        MarkerState::Ours(marker) => marker,
    };
    let backup = match fs::read(&backup_path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return needs_user,
        Err(error) => return Err(error),
    };
    let Range { start, end } = marker.cut;
    if checksum(&backup) != marker.checksum || start >= end || end > backup.len() {
        return needs_user;
    }
    let current = match fs::read(log) {
        Ok(bytes) => bytes,
        // Not even the empty file that a truncation leaves.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return needs_user,
        Err(error) => return Err(error),
    };
    let finished = current == [&backup[..start], &backup[end..]].concat();
    if finished || current == backup {
        // The marker goes first: a marker without a backup would need the user.
        fs::remove_file(&marker_path)?;
        let _ = remove_if_exists(&backup_path);
        return Ok(if finished {
            Recovery::Finished
        } else {
            Recovery::NotStarted
        });
    }
    needs_user
}

/// Removes the marker of an interrupted archiving, which the user has dealt
/// with, so that appending and archiving go on. The backup stays.
///
/// # Errors
///
/// Fails if the marker exists and cannot be removed.
pub fn dismiss_interrupted_archiving(dir: &Path) -> io::Result<()> {
    remove_if_exists(&dir.join(ARCHIVE_MARKER_NAME))
}

/// What a marker file says.
struct Marker {
    cut: Range<usize>,
    checksum: String,
}

enum MarkerState {
    Ours(Marker),
    /// Written for another log path.
    Foreign,
    Malformed,
}

/// Whether two spellings of a log path name the same file: equal, or both
/// resolving to the same path (`./` parts, links, a relative path).
fn same_path(marked: &str, log: &str) -> bool {
    marked == log
        || matches!(
            (fs::canonicalize(marked), fs::canonicalize(log)),
            (Ok(marked), Ok(log)) if marked == log
        )
}

/// Reads a marker: lines `log=`, `cut-start=`, `cut-end=` and `checksum=`, in
/// this order, each with a final line break (a carriage return before it is
/// tolerated). One that does not name `log` as its log, in whatever spelling,
/// is [`MarkerState::Foreign`]; one with no line naming a log is malformed.
fn read_marker(bytes: &[u8], log: &str) -> MarkerState {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return MarkerState::Malformed;
    };
    let mut lines: Vec<&str> = text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let Some(marked) = lines.iter().find_map(|line| line.strip_prefix("log=")) else {
        return MarkerState::Malformed;
    };
    if !same_path(marked, log) {
        return MarkerState::Foreign;
    }
    let [_, start, end, checksum] = lines.as_slice() else {
        return MarkerState::Malformed;
    };
    let (Some(start), Some(end), Some(checksum)) = (
        start.strip_prefix("cut-start="),
        end.strip_prefix("cut-end="),
        checksum.strip_prefix("checksum="),
    ) else {
        return MarkerState::Malformed;
    };
    let (Ok(start), Ok(end)) = (start.parse(), end.parse()) else {
        return MarkerState::Malformed;
    };
    MarkerState::Ours(Marker {
        cut: start..end,
        checksum: checksum.to_owned(),
    })
}

/// The checksum of the backup as written to the marker: 16 lowercase hex digits.
fn checksum(bytes: &[u8]) -> String {
    format!("{:016x}", fnv1a64(bytes))
}

/// FNV-1a, 64 bits. It only has to notice a backup that is not the one the
/// marker was written for, not to resist attacks.
fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;
    use timelog_core::DEFAULT_VIRTUAL_MIDNIGHT;

    use super::*;

    #[test]
    fn fnv1a64_known_values() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(checksum(b""), "cbf29ce484222325");
        assert_eq!(checksum(b"a").len(), 16);
    }

    #[test]
    fn log_changed_before_rewrite_is_left_alone() {
        let temp = tempdir().unwrap();
        let log = temp.path().join("timelog.txt");
        let dir = temp.path().join("archive");
        let original: &[u8] = b"2026-09-01 08:00: arrived\n2026-10-01 08:00: arrived\n";
        fs::write(&log, original).unwrap();
        let cutoff = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();

        let result = archive_log_with(
            &log,
            &dir,
            cutoff,
            DEFAULT_VIRTUAL_MIDNIGHT,
            || {
                let mut file = OpenOptions::new().append(true).open(&log).unwrap();
                file.write_all(b"2026-10-01 09:00: edited meanwhile\n")
                    .unwrap();
            },
            || (),
        );

        assert!(
            matches!(result, Err(ArchiveFileError::Changed)),
            "{result:?}"
        );
        assert_eq!(
            fs::read(&log).unwrap(),
            [original, b"2026-10-01 09:00: edited meanwhile\n"].concat()
        );
        assert_eq!(
            fs::read(archive_file_path(
                &dir,
                YearMonth {
                    year: 2026,
                    month: 9
                }
            ))
            .unwrap(),
            b"2026-09-01 08:00: arrived\n"
        );
        assert!(!dir.join(ARCHIVE_BACKUP_NAME).exists());
        assert!(!dir.join(ARCHIVE_MARKER_NAME).exists());
    }

    #[test]
    fn log_changed_after_the_second_look_is_caught_through_the_handle() {
        let temp = tempdir().unwrap();
        let log = temp.path().join("timelog.txt");
        let dir = temp.path().join("archive");
        let original: &[u8] = b"2026-09-01 08:00: arrived\n2026-10-01 08:00: arrived\n";
        fs::write(&log, original).unwrap();
        let cutoff = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();

        let result = archive_log_with(
            &log,
            &dir,
            cutoff,
            DEFAULT_VIRTUAL_MIDNIGHT,
            || (),
            || {
                let mut file = OpenOptions::new().append(true).open(&log).unwrap();
                file.write_all(b"2026-10-01 09:00: edited at the last moment\n")
                    .unwrap();
            },
        );

        assert!(
            matches!(result, Err(ArchiveFileError::Changed)),
            "{result:?}"
        );
        assert_eq!(
            fs::read(&log).unwrap(),
            [original, b"2026-10-01 09:00: edited at the last moment\n"].concat()
        );
        assert!(!dir.join(ARCHIVE_BACKUP_NAME).exists());
        assert!(!dir.join(ARCHIVE_MARKER_NAME).exists());
    }

    #[test]
    fn changed_log_is_recognised_again_by_the_next_run() {
        // The months written in the failed run are not added a second time.
        let temp = tempdir().unwrap();
        let log = temp.path().join("timelog.txt");
        let dir = temp.path().join("archive");
        fs::write(
            &log,
            "2026-09-01 08:00: arrived\n2026-10-01 08:00: arrived\n",
        )
        .unwrap();
        let cutoff = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        let _ = archive_log_with(
            &log,
            &dir,
            cutoff,
            DEFAULT_VIRTUAL_MIDNIGHT,
            || {
                let mut file = OpenOptions::new().append(true).open(&log).unwrap();
                file.write_all(b"2026-10-02 08:00: more\n").unwrap();
            },
            || (),
        );

        archive_log(&log, &dir, cutoff, DEFAULT_VIRTUAL_MIDNIGHT)
            .unwrap()
            .unwrap();

        assert_eq!(
            fs::read(&log).unwrap(),
            b"2026-10-01 08:00: arrived\n2026-10-02 08:00: more\n"
        );
        assert_eq!(
            fs::read(archive_file_path(
                &dir,
                YearMonth {
                    year: 2026,
                    month: 9
                }
            ))
            .unwrap(),
            b"2026-09-01 08:00: arrived\n"
        );
    }

    #[test]
    fn log_missing_at_the_rewrite_is_an_error_and_cleans_up() {
        let temp = tempdir().unwrap();
        let log = temp.path().join("timelog.txt");
        let dir = temp.path().join("archive");
        fs::write(&log, "2026-09-01 08:00: arrived\n").unwrap();
        let cutoff = NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();

        let result = archive_log_with(
            &log,
            &dir,
            cutoff,
            DEFAULT_VIRTUAL_MIDNIGHT,
            || {
                fs::remove_file(&log).unwrap();
            },
            || (),
        );

        // A missing log reads as empty, so it differs from what was read.
        assert!(
            matches!(result, Err(ArchiveFileError::Changed)),
            "{result:?}"
        );
        assert!(!log.exists(), "the file must not be created");
        assert!(!dir.join(ARCHIVE_BACKUP_NAME).exists());
        assert!(!dir.join(ARCHIVE_MARKER_NAME).exists());
    }

    /// The state a failed rewrite leaves: backup and marker for `backup[3..9]`
    /// cut out, and the log as given.
    fn failed_rewrite_with(log_now: &[u8]) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let temp = tempdir().unwrap();
        let log = temp.path().join("timelog.txt");
        let dir = temp.path().join("archive");
        let backup: &[u8] = b"abcdefghijklmnop";
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join(ARCHIVE_BACKUP_NAME), backup).unwrap();
        fs::write(
            dir.join(ARCHIVE_MARKER_NAME),
            format!(
                "log={}\ncut-start=3\ncut-end=9\nchecksum={}\n",
                log.to_str().unwrap(),
                checksum(backup)
            ),
        )
        .unwrap();
        fs::write(&log, log_now).unwrap();
        (temp, log, dir)
    }

    fn failure() -> io::Error {
        io::Error::other("disk full")
    }

    #[test]
    fn failed_rewrite_that_emptied_the_log_keeps_everything_for_the_user() {
        for log_now in [b"".as_slice(), b"abcjk", b"abcjklmnopq"] {
            let (_temp, log, dir) = failed_rewrite_with(log_now);

            let error = after_failed_rewrite(&log, &dir, failure());

            assert!(
                matches!(&error, ArchiveFileError::Interrupted { backup } if *backup == dir.join(ARCHIVE_BACKUP_NAME)),
                "{error:?}"
            );
            assert_eq!(fs::read(&log).unwrap(), log_now);
            assert_eq!(
                fs::read(dir.join(ARCHIVE_BACKUP_NAME)).unwrap(),
                b"abcdefghijklmnop"
            );
            assert!(dir.join(ARCHIVE_MARKER_NAME).exists());
        }
    }

    #[test]
    fn failed_rewrite_that_changed_nothing_or_finished_reports_the_error_and_cleans_up() {
        for log_now in [b"abcdefghijklmnop".as_slice(), b"abcjklmnop"] {
            let (_temp, log, dir) = failed_rewrite_with(log_now);

            let error = after_failed_rewrite(&log, &dir, failure());

            assert!(
                matches!(&error, ArchiveFileError::Io(e) if e.to_string() == "disk full"),
                "{error:?}"
            );
            assert_eq!(fs::read(&log).unwrap(), log_now);
            assert!(!dir.join(ARCHIVE_BACKUP_NAME).exists());
            assert!(!dir.join(ARCHIVE_MARKER_NAME).exists());
        }
    }

    #[test]
    fn marker_is_written_as_documented() {
        let text = format!(
            "log=/l/timelog.txt\ncut-start=3\ncut-end=9\nchecksum={}\n",
            checksum(b"abc")
        );
        let MarkerState::Ours(marker) = read_marker(text.as_bytes(), "/l/timelog.txt") else {
            panic!("expected our marker");
        };
        assert_eq!((marker.cut, marker.checksum), (3..9, checksum(b"abc")));
        assert!(matches!(
            read_marker(text.as_bytes(), "/l/other.txt"),
            MarkerState::Foreign
        ));
    }

    #[test]
    fn only_lines_that_start_a_line_count_as_already_archived() {
        assert!(ends_with_lines(b"a\nb\n", b"b\n"));
        assert!(ends_with_lines(b"b\n", b"b\n"));
        assert!(ends_with_lines(b"a\r\nb\n", b"b\n"));
        assert!(!ends_with_lines(b"ab\n", b"b\n"));
        assert!(!ends_with_lines(b"a\n", b""));
        assert!(!ends_with_lines(b"a\n", b"b\n"));
    }

    #[test]
    fn errors_describe_themselves() {
        let overlap = ArchiveFileError::Overlap {
            file: PathBuf::from("a.txt"),
            latest: NaiveDate::from_ymd_opt(2026, 9, 20)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap(),
            earliest_new: NaiveDate::from_ymd_opt(2026, 9, 15)
                .unwrap()
                .and_hms_opt(8, 0, 0)
                .unwrap(),
        };
        assert_eq!(
            overlap.to_string(),
            "the archive file a.txt already holds an entry from 2026-09-20 09:00, which is not \
             earlier than the earliest entry to add, from 2026-09-15 08:00"
        );
        assert_eq!(
            ArchiveFileError::Refused(ArchiveRefusal::Unsorted(vec![2, 5])).to_string(),
            "entries are out of order across months, at lines 2, 5"
        );
        assert_eq!(
            ArchiveFileError::Interrupted {
                backup: PathBuf::from("b.txt")
            }
            .to_string(),
            "archiving was interrupted and the log file needs attention; \
             a copy of it from before is at b.txt"
        );
    }
}
