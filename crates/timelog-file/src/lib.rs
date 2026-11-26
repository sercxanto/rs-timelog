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

/// Why an entry could not be appended to the log file.
#[derive(Debug)]
pub enum AppendFileError {
    /// The text cannot become an entry; nothing was written.
    Text(AppendError),
    /// The file could not be read or written.
    Io(io::Error),
}

impl fmt::Display for AppendFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(error) => error.fmt(f),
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

/// Reads and parses the log file. A missing file counts as an empty one.
///
/// # Errors
///
/// Fails if the file exists but cannot be read.
pub fn read_log(path: &Path) -> io::Result<ParsedLog> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    Ok(parse_log(&bytes))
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
/// neither changed nor created. [`AppendFileError::Io`] if reading, writing or
/// syncing fails; after a failed write or sync, some or all of the new text may
/// be in the file.
pub fn append_entry(
    path: &Path,
    now: NaiveDateTime,
    text: &str,
    vm: NaiveTime,
) -> Result<(), AppendFileError> {
    let log = read_log(path)?;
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
