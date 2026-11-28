//! Access to the log file on disk.
//!
//! This is the only code of rs-timelog that touches the user's log file. It
//! never truncates, rewrites or replaces an existing file: the file only ever
//! grows by appending at its end.

use std::error::Error;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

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
    /// The file could not be read or written.
    Io(io::Error),
}

impl fmt::Display for AppendFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(error) => error.fmt(f),
            Self::Utf16 => f.write_str(
                "the file is UTF-16 text (it starts with a UTF-16 byte order mark), \
                 but entries can only be appended to UTF-8 text",
            ),
            Self::Io(error) => error.fmt(f),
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
/// [`AppendFileError::Io`] if reading, writing or syncing fails; after a failed
/// write or sync, some or all of the new text may be in the file.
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
    // Append mode puts the text at the end even if the file has grown meanwhile.
    let mut file = OpenOptions::new().append(true).create(true).open(path)?;
    file.write_all(appended.as_bytes())?;
    file.sync_all()?;
    Ok(())
}

/// Creates an empty log file along with any missing directories.
///
/// # Errors
///
/// Fails with [`io::ErrorKind::AlreadyExists`] if there already is a file at
/// `path`, which is left as it is.
pub fn create_log_file(path: &Path) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    OpenOptions::new().write(true).create_new(true).open(path)?;
    Ok(())
}
