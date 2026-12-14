//! Watching the log file for changes, made by this program or any other.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use notify_debouncer_mini::notify::{self, RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};
use same_file::Handle;

/// Changes in quick succession are reported once, this long after them.
const DEBOUNCE: Duration = Duration::from_millis(250);

/// How often it is looked at where the log file is, as that may change without
/// a change in a folder that is watched.
const LOCATE_EVERY: Duration = Duration::from_secs(2);

/// Whether the files of this system are told apart by case. Windows and macOS
/// report a name as it is on disk, which may differ in case from the one a path
/// was written with.
const FILES_IGNORE_CASE: bool = cfg!(any(windows, target_os = "macos"));

/// Watches a log file until it is dropped. The callback is dropped soon after,
/// not necessarily before the drop returns.
pub struct LogWatcher {
    /// Dropping it tells the thread to end. The thread is not waited for: it may
    /// be stuck in a call to a file system that does not answer, and the drop
    /// happens while the settings of the app are being changed.
    _stop: Sender<()>,
}

type Callback<F> = Arc<Mutex<F>>;

/// Calls `on_change`, on a thread of the watcher, when the file at `path` has
/// been written to, created, removed or replaced. Reading it is no change.
///
/// The folder of the file is watched, not the file itself, as editors often
/// replace a file by renaming another one onto it. If the path is a link, the
/// folder of the file it leads to is watched as well.
///
/// What is watched is looked at again every few seconds. If the folders have
/// changed, for example because one was removed and made again, because one has
/// appeared or because a link points elsewhere, they are watched anew and
/// `on_change` is called, as the log may have changed meanwhile.
///
/// # Errors
///
/// Fails if `path` names no file or a folder it is in cannot be watched. A
/// folder that is not there is no failure; it is watched once it is.
pub fn watch_log(path: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<LogWatcher> {
    if path.file_name().is_none() {
        return Err(notify::Error::generic("the path names no file"));
    }
    let on_change = Arc::new(Mutex::new(on_change));
    let place = Place::find(path);
    let debouncer = watch_place(&place, &on_change)?;
    let (stop, stopped) = mpsc::channel();
    let path = path.to_path_buf();
    thread::Builder::new()
        .name("log watcher".into())
        .spawn(move || keep_watching(&path, place, debouncer, &on_change, &stopped))
        .map_err(notify::Error::io)?;
    Ok(LogWatcher { _stop: stop })
}

/// Where a log file is, as far as watching it is concerned.
#[derive(PartialEq, Eq)]
struct Place {
    /// The folders that are there, to be watched, each with what tells it from
    /// another folder at the same path.
    folders: Vec<(PathBuf, Handle)>,
    /// The names the file has: the one in the path, and the one of the file a
    /// link leads to.
    names: Vec<OsString>,
}

impl Place {
    /// Looks where the file at `path` is, which must name a file.
    fn find(path: &Path) -> Self {
        let mut folders = vec![folder_of(path).to_path_buf()];
        let mut names: Vec<OsString> = path
            .file_name()
            .map(OsStr::to_os_string)
            .into_iter()
            .collect();
        if let Ok(real) = fs::canonicalize(path) {
            folders.extend(real.parent().map(Path::to_path_buf));
            names.extend(real.file_name().map(OsStr::to_os_string));
        }
        names.sort();
        names.dedup();
        let mut found: Vec<(PathBuf, Handle)> = Vec::new();
        for folder in folders {
            // A folder that is not there cannot be opened.
            if let Ok(handle) = Handle::from_path(&folder)
                && found.iter().all(|(_, other)| *other != handle)
            {
                found.push((folder, handle));
            }
        }
        Self {
            folders: found,
            names,
        }
    }
}

/// Whether `name` is one of the `names` of a log file.
fn is_log(names: &[OsString], name: &OsStr) -> bool {
    names
        .iter()
        .any(|own| same_name(own, name, FILES_IGNORE_CASE))
}

/// Starts watching the folders of `place`; none if there are none.
fn watch_place<F: Fn() + Send + 'static>(
    place: &Place,
    on_change: &Callback<F>,
) -> notify::Result<Option<Debouncer<RecommendedWatcher>>> {
    if place.folders.is_empty() {
        return Ok(None);
    }
    let names = place.names.clone();
    let on_change = Arc::clone(on_change);
    // As configured by default, the debouncer leaves out events for opening and
    // reading files. Reading the log after a change would count as the next
    // change otherwise, and so on without end.
    let mut debouncer = new_debouncer(DEBOUNCE, move |result: DebounceEventResult| match result {
        Ok(DebouncedEventBatch::Events(events)) => {
            if events.iter().any(|event| {
                event
                    .path
                    .file_name()
                    .is_some_and(|name| is_log(&names, name))
            }) {
                call(&on_change);
            }
        }
        // Events have been lost, and one of them may have been about the log.
        Ok(DebouncedEventBatch::Rescan) => call(&on_change),
        // The kinds of batches may grow.
        Ok(_) => {}
        Err(error) => log::warn!("Watching the log file failed: {error}"),
    })?;
    for (folder, _) in &place.folders {
        debouncer
            .watcher()
            .watch(folder, RecursiveMode::NonRecursive)?;
    }
    Ok(Some(debouncer))
}

fn call<F: Fn()>(on_change: &Callback<F>) {
    // A panic in the callback leaves nothing to be repaired here.
    (on_change.lock().unwrap_or_else(PoisonError::into_inner))();
}

/// Watches anew whenever the place of the log file at `path` has changed, until
/// `stopped` is closed.
fn keep_watching<F: Fn() + Send + 'static>(
    path: &Path,
    mut place: Place,
    mut _watching: Option<Debouncer<RecommendedWatcher>>,
    on_change: &Callback<F>,
    stopped: &Receiver<()>,
) {
    while stopped.recv_timeout(LOCATE_EVERY) == Err(RecvTimeoutError::Timeout) {
        let found = Place::find(path);
        if found == place {
            continue;
        }
        // The old watching goes after the new one has started. A failure is
        // reported once and not tried again before the place changes again.
        _watching = watch_place(&found, on_change)
            .inspect_err(|error| log::warn!("Not watching {}: {error}", path.display()))
            .ok()
            .flatten();
        place = found;
        // The log may have changed while nobody was watching.
        call(on_change);
    }
}

/// Whether `left` and `right` name the same file in a folder, given whether the
/// files of the system are told apart by case.
fn same_name(left: &OsStr, right: &OsStr, ignore_case: bool) -> bool {
    left == right
        || ignore_case
            && left.to_string_lossy().to_lowercase() == right.to_string_lossy().to_lowercase()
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

    /// Starts watching `log`, which may be neither a file nor in a folder yet.
    fn watch_path(log: &Path) -> (LogWatcher, Receiver<()>) {
        let (sender, calls) = channel();
        let watcher = watch_log(log, move || {
            let _ = sender.send(());
        })
        .unwrap();
        settle(&calls);
        (watcher, calls)
    }

    #[cfg(unix)]
    #[test]
    fn notifies_on_a_change_of_the_file_a_link_points_to_in_another_folder() {
        let directory = TempDir::new().unwrap();
        let elsewhere = directory.path().join("elsewhere");
        let linked = directory.path().join("linked");
        fs::create_dir(&elsewhere).unwrap();
        fs::create_dir(&linked).unwrap();
        let target = elsewhere.join("real.txt");
        fs::write(&target, LINE).unwrap();
        let log = linked.join("timelog.txt");
        std::os::unix::fs::symlink(&target, &log).unwrap();
        let (_watcher, calls) = watch_path(&log);
        append(&target);
        assert_called(&calls);
    }

    #[cfg(unix)]
    #[test]
    fn follows_a_link_that_is_pointed_at_another_folder() {
        let directory = TempDir::new().unwrap();
        let first = directory.path().join("first");
        let second = directory.path().join("second");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        fs::write(first.join("real.txt"), LINE).unwrap();
        fs::write(second.join("real.txt"), LINE).unwrap();
        let log = directory.path().join("timelog.txt");
        std::os::unix::fs::symlink(first.join("real.txt"), &log).unwrap();
        let (_watcher, calls) = watch_path(&log);
        fs::remove_file(&log).unwrap();
        std::os::unix::fs::symlink(second.join("real.txt"), &log).unwrap();
        assert_called(&calls);
        settle(&calls);
        append(&second.join("real.txt"));
        assert_called(&calls);
    }

    #[cfg(unix)]
    #[test]
    fn notifies_on_changes_of_a_file_that_a_link_comes_to_point_at_later() {
        let directory = TempDir::new().unwrap();
        let elsewhere = directory.path().join("elsewhere");
        let target = elsewhere.join("real.txt");
        let log = directory.path().join("timelog.txt");
        // The link leads nowhere yet, as the folder of the file is not there.
        std::os::unix::fs::symlink(&target, &log).unwrap();
        let (_watcher, calls) = watch_path(&log);
        fs::create_dir(&elsewhere).unwrap();
        fs::write(&target, LINE).unwrap();
        assert_called(&calls);
        settle(&calls);
        append(&target);
        assert_called(&calls);
    }

    #[test]
    fn notifies_when_a_folder_that_is_not_there_appears_with_the_log() {
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("gtimelog");
        let log = folder.join("timelog.txt");
        let (_watcher, calls) = watch_path(&log);
        fs::create_dir(&folder).unwrap();
        fs::write(&log, LINE).unwrap();
        assert_called(&calls);
        settle(&calls);
        append(&log);
        assert_called(&calls);
    }

    #[test]
    fn notifies_on_changes_in_a_folder_that_was_removed_and_made_again() {
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("gtimelog");
        fs::create_dir(&folder).unwrap();
        let log = folder.join("timelog.txt");
        fs::write(&log, LINE).unwrap();
        let (_watcher, calls) = watch_path(&log);
        fs::remove_dir_all(&folder).unwrap();
        settle(&calls);
        fs::create_dir(&folder).unwrap();
        fs::write(&log, LINE).unwrap();
        assert_called(&calls);
        settle(&calls);
        append(&log);
        assert_called(&calls);
    }

    #[test]
    fn names_are_compared_without_regard_to_case_where_files_are() {
        let name = OsStr::new("Timelog.txt");
        assert!(same_name(name, OsStr::new("Timelog.txt"), false));
        assert!(!same_name(name, OsStr::new("timelog.txt"), false));
        assert!(same_name(name, OsStr::new("timelog.TXT"), true));
        assert!(!same_name(name, OsStr::new("timelog.txt~"), true));
    }

    #[test]
    fn dropping_the_watcher_does_not_wait_for_a_callback_that_is_busy() {
        let directory = TempDir::new().unwrap();
        let folder = directory.path().join("gtimelog");
        let (entered, inside) = channel();
        let (release, held) = channel::<()>();
        let watcher = watch_log(&folder.join("timelog.txt"), move || {
            let _ = entered.send(());
            // Busy for longer than the drop may take.
            let _ = held.recv_timeout(Duration::from_secs(5));
        })
        .unwrap();
        // The watcher finds the folder, and the callback is called and stays in.
        fs::create_dir(&folder).unwrap();
        inside.recv_timeout(ARRIVAL).expect("no call");
        let start = Instant::now();
        drop(watcher);
        assert!(start.elapsed() < Duration::from_secs(2), "the drop waited");
        let _ = release.send(());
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
