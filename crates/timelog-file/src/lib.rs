//! Access to the log file on disk.
//!
//! This is the only code of rs-timelog that touches the user's log file. The
//! file only ever grows by appending at its end, with one exception: archiving
//! old months shortens it in place, safely and recoverably, as described in
//! the [`archive`] module.

mod archive;

pub use archive::{
    ARCHIVE_BACKUP_NAME, ARCHIVE_MARKER_NAME, ArchiveFileError, Archived, Recovery,
    archive_file_path, archive_log, dismiss_interrupted_archiving, recover_archiving,
};

use std::error::Error;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::{NaiveDateTime, NaiveTime};
use timelog_core::{AppendError, ParsedLog, append_text, parse_log, platform_line_ending};

/// How many symbolic links in a row are followed, as many as Linux does.
const MAX_LINKS: usize = 40;

/// Why an entry could not be appended to the log file.
#[derive(Debug)]
pub enum AppendFileError {
    /// The text cannot become an entry; nothing was written.
    Text(AppendError),
    /// The file starts with a UTF-16 byte order mark; nothing was written.
    Utf16,
    /// The file could not be read or opened; nothing was written.
    Io(io::Error),
    /// Writing to the file failed. `outcome` says how much of the entry got in.
    Write {
        /// The error of the write.
        error: io::Error,
        /// What the file looked like when read again afterwards.
        outcome: WriteOutcome,
    },
    /// The whole entry was written, but syncing it to the disk failed.
    NotSynced(io::Error),
}

/// How much of an entry is in the file after a write failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteOutcome {
    /// The file has the length it had before: nothing of the entry got in.
    NothingWritten,
    /// The file grew by a prefix of the appended text, which may be all of it.
    Partial,
    /// It cannot be told, say because the file could not be read again or
    /// something else has changed it meanwhile.
    Unknown,
}

impl fmt::Display for AppendFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(error) => error.fmt(f),
            Self::Utf16 => f.write_str(
                "the file is UTF-16 text (it starts with a UTF-16 byte order mark), \
                 but entries can only be appended to UTF-8 text",
            ),
            Self::Io(error) | Self::NotSynced(error) | Self::Write { error, .. } => error.fmt(f),
        }
    }
}

// No `source`: the message of the cause already is the message of this error.
impl Error for AppendFileError {}

impl From<AppendError> for AppendFileError {
    fn from(error: AppendError) -> Self {
        Self::Text(error)
    }
}

impl From<io::Error> for AppendFileError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Whether the log file is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogFileStatus {
    /// There is something at its path.
    Exists,
    /// There is no file, but the folder for it: appending creates the file.
    Missing,
    /// There is neither the file nor its folder: appending fails.
    FolderMissing,
}

/// Says whether the log file at `path` is there.
///
/// # Errors
///
/// Fails if that cannot be told, say for lack of permissions.
pub fn log_file_status(path: &Path) -> io::Result<LogFileStatus> {
    match fs::metadata(path) {
        Ok(_) => return Ok(LogFileStatus::Exists),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    // Appending through a symbolic link creates the file the link leads to. The
    // limit is only for links changing meanwhile: a circle is an error above.
    let mut target = path.to_path_buf();
    for _ in 0..MAX_LINKS {
        let Ok(next) = fs::read_link(&target) else {
            break;
        };
        // A relative target starts at the folder of its link.
        target = folder_of(&target).join(next);
    }
    match fs::metadata(folder_of(&target)) {
        Ok(folder) if folder.is_dir() => Ok(LogFileStatus::Missing),
        Ok(_) => Ok(LogFileStatus::FolderMissing),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(LogFileStatus::FolderMissing),
        Err(error) => Err(error),
    }
}

/// The folder the file at `path` is in.
fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        // A bare file name, which stands for a file in the working directory.
        _ => Path::new("."),
    }
}

/// Reads and parses the log file. A missing file counts as an empty one.
///
/// # Errors
///
/// Fails if the file exists but cannot be read.
pub fn read_log(path: &Path) -> io::Result<ParsedLog> {
    Ok(parse_log(&read_bytes(path)?))
}

/// Says whether the file at `path` looks unrelated to a time log: it has at
/// least one line that is not blank, but no valid entry. A file with only
/// comments counts as unrelated; an empty file, one with only blank lines and a
/// missing one do not. A UTF-8 byte order mark is not content.
///
/// # Errors
///
/// Fails if the file exists but cannot be read.
pub fn is_unrelated_log(path: &Path) -> io::Result<bool> {
    let bytes = read_bytes(path)?;
    let content = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    if content.iter().all(u8::is_ascii_whitespace) {
        return Ok(false);
    }
    Ok(parse_log(&bytes).entries.is_empty())
}

/// The contents of the log file, none for a missing file.
fn read_bytes(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Whether `bytes` start with a byte order mark of UTF-16, of either byte order.
fn is_utf16(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF])
}

/// Appends an entry ending `now` to the log file, with `vm` as the virtual
/// midnight.
///
/// The file is read afresh on every call, because other programs may have
/// changed it. A missing file is created, a missing directory is not. See
/// [`append_text`] for what gets written.
///
/// # Errors
///
/// [`AppendFileError::Text`] if `text` cannot become an entry; the file is then
/// neither changed nor created. [`AppendFileError::Utf16`] if the file is
/// UTF-16 text, which UTF-8 appended to it would garble; it is left as it is.
/// [`AppendFileError::Io`] if reading or opening the file fails; nothing was
/// written then. [`AppendFileError::Write`] if writing fails: the file is read
/// again, and the [`WriteOutcome`] says whether none, the first part or an
/// unknown amount of the entry is in it (the file is only read, never repaired).
/// [`AppendFileError::NotSynced`] if the entry was written completely and only
/// syncing it to the disk failed.
pub fn append_entry(
    path: &Path,
    now: NaiveDateTime,
    text: &str,
    vm: NaiveTime,
) -> Result<(), AppendFileError> {
    let bytes = read_bytes(path)?;
    if is_utf16(&bytes) {
        return Err(AppendFileError::Utf16);
    }
    let log = parse_log(&bytes);
    let appended = append_text(&log, now, text, vm, platform_line_ending())?;
    // A file created here is an entry in its folder, which must last too.
    let created = !path.exists();
    // Append mode puts the text at the end even if the file has grown meanwhile.
    let mut file = OpenOptions::new().append(true).create(true).open(path)?;
    // The length before the write, to tell later what of it got into the file.
    // If it cannot be had, the length of what was read stands in for it.
    let len_before = file
        .metadata()
        .map_or_else(|_| bytes.len() as u64, |metadata| metadata.len());
    if let Err(error) = file.write_all(appended.as_bytes()) {
        let outcome = classify_failed_write(len_before, read_bytes(path), appended.as_bytes());
        return Err(AppendFileError::Write { error, outcome });
    }
    let synced = file.sync_all().map_err(AppendFileError::NotSynced);
    if created {
        sync_dir(folder_of(path));
    }
    synced
}

/// Says how much of `appended` is in the file after writing it failed.
///
/// `len_before` is the length of the file before the write and `after` what
/// reading the file again gave.
fn classify_failed_write(
    len_before: u64,
    after: io::Result<Vec<u8>>,
    appended: &[u8],
) -> WriteOutcome {
    let Ok(after) = after else {
        return WriteOutcome::Unknown;
    };
    let Ok(len_before) = usize::try_from(len_before) else {
        return WriteOutcome::Unknown;
    };
    match after.get(len_before..) {
        Some([]) => WriteOutcome::NothingWritten,
        Some(new) if appended.starts_with(new) => WriteOutcome::Partial,
        // Other new bytes, or a file shorter than before.
        _ => WriteOutcome::Unknown,
    }
}

/// Creates an empty log file along with any missing directories, and makes
/// the new file and folders last, as far as the system lets us.
///
/// # Errors
///
/// Fails with [`io::ErrorKind::AlreadyExists`] if there already is a file at
/// `path`, which is left as it is.
pub fn create_log_file(path: &Path) -> io::Result<()> {
    let folder = folder_of(path);
    create_dirs_synced(folder)?;
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    // The file is there, so syncing is no reason to fail: it is only lost if
    // the system goes down before it has written the entry by itself.
    let _ = file.sync_all();
    sync_dir(folder);
    Ok(())
}

/// Creates `dir` and the folders above it that are missing, and syncs the
/// folder each of them is an entry of. Returns those folders, top first.
pub(crate) fn create_dirs_synced(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut missing = Vec::new();
    let mut current = dir;
    while !current.exists() {
        missing.push(current);
        match current.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => current = parent,
            _ => break,
        }
    }
    fs::create_dir_all(dir)?;
    let synced: Vec<PathBuf> = missing
        .iter()
        .rev()
        .map(|folder| folder_of(folder).to_path_buf())
        .collect();
    for folder in &synced {
        sync_dir(folder);
    }
    Ok(synced)
}

/// Makes the entries of a folder last, as far as the system lets us. On Unix
/// the folder is synced; failures are ignored, as some file systems cannot.
/// Windows offers no such call for folders, and NTFS journals new entries.
pub(crate) fn sync_dir(dir: &Path) {
    #[cfg(unix)]
    if let Ok(folder) = File::open(dir) {
        let _ = folder.sync_all();
    }
    #[cfg(not(unix))]
    let _ = dir;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creating_folders_syncs_the_folder_of_each_new_one() {
        let root = tempfile::tempdir().unwrap();
        let deep = root.path().join("a/b/c");

        let synced = create_dirs_synced(&deep).unwrap();

        assert!(deep.is_dir());
        let a = root.path().join("a");
        assert_eq!(synced, [root.path().to_path_buf(), a.clone(), a.join("b")]);
        // Nothing is new the second time.
        assert_eq!(create_dirs_synced(&deep).unwrap(), Vec::<PathBuf>::new());
    }

    #[test]
    fn the_folder_of_a_bare_file_name_is_the_current_one() {
        assert_eq!(folder_of(Path::new("timelog.txt")), Path::new("."));
        assert_eq!(folder_of(Path::new("logs/timelog.txt")), Path::new("logs"));
    }

    fn unreadable() -> io::Result<Vec<u8>> {
        Err(io::Error::other("cannot read"))
    }

    #[test]
    fn failed_write_with_unreadable_file_is_unknown() {
        assert_eq!(
            classify_failed_write(5, unreadable(), b"entry\n"),
            WriteOutcome::Unknown
        );
    }

    #[test]
    fn failed_write_leaving_the_length_is_nothing_written() {
        assert_eq!(
            classify_failed_write(5, Ok(b"12345".to_vec()), b"entry\n"),
            WriteOutcome::NothingWritten
        );
        assert_eq!(
            classify_failed_write(0, Ok(Vec::new()), b"entry\n"),
            WriteOutcome::NothingWritten
        );
    }

    #[test]
    fn failed_write_leaving_the_start_of_the_entry_is_partial() {
        assert_eq!(
            classify_failed_write(5, Ok(b"12345en".to_vec()), b"entry\n"),
            WriteOutcome::Partial
        );
        // All of it got in, only the call failed.
        assert_eq!(
            classify_failed_write(5, Ok(b"12345entry\n".to_vec()), b"entry\n"),
            WriteOutcome::Partial
        );
    }

    #[test]
    fn failed_write_with_other_bytes_or_a_shorter_file_is_unknown() {
        assert_eq!(
            classify_failed_write(5, Ok(b"12345other".to_vec()), b"entry\n"),
            WriteOutcome::Unknown
        );
        assert_eq!(
            classify_failed_write(5, Ok(b"12345entry\nmore".to_vec()), b"entry\n"),
            WriteOutcome::Unknown
        );
        assert_eq!(
            classify_failed_write(5, Ok(b"123".to_vec()), b"entry\n"),
            WriteOutcome::Unknown
        );
    }
}
