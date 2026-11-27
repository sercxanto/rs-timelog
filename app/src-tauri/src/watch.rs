//! Watching the log file for changes, made by this program or any other.

use std::path::Path;
use std::time::Duration;

use notify_debouncer_mini::notify::{self, RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};

/// Changes in quick succession are reported once, this long after them.
const DEBOUNCE: Duration = Duration::from_millis(250);

/// Watches a log file until it is dropped.
pub struct LogWatcher {
    /// Dropping it ends the watching.
    _debouncer: Debouncer<RecommendedWatcher>,
}

/// Calls `on_change`, on a thread of the watcher, when the file at `path` has
/// been written to, created, removed or replaced. Reading it is no change.
///
/// The folder of the file is watched, not the file itself, as editors often
/// replace a file by renaming another one onto it.
///
/// # Errors
///
/// Fails if `path` names no file or its folder cannot be watched, for example
/// because there is none.
pub fn watch_log(path: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<LogWatcher> {
    let name = path
        .file_name()
        .ok_or_else(|| notify::Error::generic("the path names no file"))?
        .to_os_string();
    // As configured by default, the debouncer leaves out events for opening and
    // reading files. Reading the log after a change would count as the next
    // change otherwise, and so on without end.
    let mut debouncer = new_debouncer(DEBOUNCE, move |result: DebounceEventResult| match result {
        Ok(DebouncedEventBatch::Events(events)) => {
            if events
                .iter()
                .any(|event| event.path.file_name() == Some(&name))
            {
                on_change();
            }
        }
        // Events have been lost, and one of them may have been about the log.
        Ok(DebouncedEventBatch::Rescan) => on_change(),
        // The kinds of batches may grow.
        Ok(_) => {}
        Err(error) => log::warn!("Watching the log file failed: {error}"),
    })?;
    debouncer
        .watcher()
        .watch(folder_of(path), RecursiveMode::NonRecursive)?;
    Ok(LogWatcher {
        _debouncer: debouncer,
    })
}

/// The folder the file at `path` is in.
fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        // A bare file name, which stands for a file in the working directory.
        _ => Path::new("."),
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    use tempfile::TempDir;
    use timelog_file::read_log;

    use super::*;

    /// Long enough for a call to arrive, also on a busy machine.
    const ARRIVAL: Duration = Duration::from_secs(10);
    /// How long without a call it takes to say that none comes: several times
    /// the time changes are collected for.
    const SILENCE: Duration = Duration::from_secs(1);
    const LINE: &str = "2026-11-26 08:30: arrived\n";

    /// A watched log file `timelog.txt` in a directory of its own.
    struct Watched {
        // First, so that it goes before the directory it watches.
        watcher: LogWatcher,
        directory: TempDir,
        log: PathBuf,
        calls: Receiver<()>,
    }

    /// Starts watching a log file with `content`, or one that is not there.
    fn watched(content: Option<&str>) -> Watched {
        let directory = TempDir::new().unwrap();
        let log = directory.path().join("timelog.txt");
        if let Some(content) = content {
            fs::write(&log, content).unwrap();
        }
        let (sender, calls) = channel();
        // The receiver may be gone while the watcher is still at work.
        let watcher = watch_log(&log, move || {
            let _ = sender.send(());
        })
        .unwrap();
        settle(&calls);
        Watched {
            watcher,
            directory,
            log,
            calls,
        }
    }

    /// Waits until no more calls come. Some systems report what was done to the
    /// files shortly before the watching began.
    fn settle(calls: &Receiver<()>) {
        let start = Instant::now();
        while calls.recv_timeout(SILENCE).is_ok() {
            assert!(start.elapsed() < ARRIVAL, "the calls do not stop");
        }
    }

    fn assert_called(calls: &Receiver<()>) {
        calls.recv_timeout(ARRIVAL).expect("no call");
    }

    /// No call comes, although the watcher is still there to make one.
    fn assert_not_called(calls: &Receiver<()>) {
        assert_eq!(calls.recv_timeout(SILENCE), Err(RecvTimeoutError::Timeout));
    }

    fn append(path: &Path) {
        let mut file = OpenOptions::new().append(true).open(path).unwrap();
        file.write_all(LINE.as_bytes()).unwrap();
    }

    #[test]
    fn notifies_on_append() {
        let watched = watched(Some(LINE));
        append(&watched.log);
        assert_called(&watched.calls);
    }

    #[test]
    fn notifies_on_every_change_not_only_the_first() {
        let watched = watched(Some(LINE));
        for _ in 0..3 {
            append(&watched.log);
            assert_called(&watched.calls);
            settle(&watched.calls);
        }
    }

    #[test]
    fn notifies_on_writing_in_place() {
        let watched = watched(Some(LINE));
        // Truncates and writes the same file, as some editors do.
        fs::write(&watched.log, "# edited\n").unwrap();
        assert_called(&watched.calls);
    }

    #[test]
    fn notifies_on_replace_by_rename() {
        let watched = watched(Some(LINE));
        let swap = watched.directory.path().join(".timelog.txt.swp");
        fs::write(&swap, "# new\n").unwrap();
        // The other file is none of the watcher's business before it takes the
        // place of the log.
        assert_not_called(&watched.calls);
        fs::rename(&swap, &watched.log).unwrap();
        assert_called(&watched.calls);
        settle(&watched.calls);
        // The new file is watched like the old one.
        append(&watched.log);
        assert_called(&watched.calls);
    }

    #[test]
    fn notifies_on_creation() {
        let watched = watched(None);
        fs::write(&watched.log, LINE).unwrap();
        assert_called(&watched.calls);
    }

    #[test]
    fn notifies_on_removal() {
        let watched = watched(Some(LINE));
        fs::remove_file(&watched.log).unwrap();
        assert_called(&watched.calls);
    }

    #[test]
    fn notifies_when_the_log_is_renamed_away() {
        let watched = watched(Some(LINE));
        fs::rename(&watched.log, watched.directory.path().join("timelog.txt~")).unwrap();
        assert_called(&watched.calls);
    }

    #[test]
    fn reading_the_log_does_not_notify() {
        let watched = watched(Some(LINE));
        // Over a longer time than changes are collected for, in the way the app
        // reads and in others.
        for _ in 0..20 {
            assert_eq!(read_log(&watched.log).unwrap().entries.len(), 1);
            assert_eq!(fs::read_to_string(&watched.log).unwrap(), LINE);
            assert!(fs::metadata(&watched.log).unwrap().is_file());
            assert_eq!(fs::read_dir(watched.directory.path()).unwrap().count(), 1);
            thread::sleep(Duration::from_millis(50));
        }
        assert_not_called(&watched.calls);
        // It was not for lack of watching.
        append(&watched.log);
        assert_called(&watched.calls);
    }

    #[test]
    fn ignores_other_files() {
        let watched = watched(Some(LINE));
        let other = watched.directory.path().join("other.txt");
        fs::write(&other, LINE).unwrap();
        append(&other);
        fs::rename(&other, watched.directory.path().join("timelog.txt.bak")).unwrap();
        assert_not_called(&watched.calls);
        append(&watched.log);
        assert_called(&watched.calls);
    }

    #[test]
    fn ignores_a_file_of_the_same_name_in_a_subfolder() {
        let directory = TempDir::new().unwrap();
        let log = directory.path().join("timelog.txt");
        let subfolder = directory.path().join("old");
        fs::create_dir(&subfolder).unwrap();
        let (sender, calls) = channel();
        let _watcher = watch_log(&log, move || {
            let _ = sender.send(());
        })
        .unwrap();
        settle(&calls);
        fs::write(subfolder.join("timelog.txt"), LINE).unwrap();
        assert_not_called(&calls);
        fs::write(&log, LINE).unwrap();
        assert_called(&calls);
    }

    #[test]
    fn dropping_the_watcher_ends_the_watching() {
        let watched = watched(Some(LINE));
        drop(watched.watcher);
        // The callback is dropped along with the watching, which closes the
        // channel without a call having come through it.
        assert_eq!(
            watched.calls.recv_timeout(ARRIVAL),
            Err(RecvTimeoutError::Disconnected)
        );
        append(&watched.log);
        assert!(watched.calls.try_recv().is_err());
    }

    #[test]
    fn a_missing_folder_cannot_be_watched() {
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("none");
        assert!(watch_log(&folder.join("timelog.txt"), || {}).is_err());
        assert!(!folder.exists());
    }

    #[test]
    fn a_path_that_names_no_file_cannot_be_watched() {
        let directory = TempDir::new().unwrap();
        assert!(watch_log(&directory.path().join(".."), || {}).is_err());
    }

    #[test]
    fn the_folder_of_a_bare_file_name_is_the_current_one() {
        assert_eq!(folder_of(Path::new("timelog.txt")), Path::new("."));
        assert_eq!(folder_of(Path::new("logs/timelog.txt")), Path::new("logs"));
        assert_eq!(folder_of(Path::new("/timelog.txt")), Path::new("/"));
    }
}
