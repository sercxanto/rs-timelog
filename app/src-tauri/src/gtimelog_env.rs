//! Asking this system for the GSettings of gtimelog. Nothing is written. A
//! program that does not answer in time is killed.

use std::cell::Cell;
use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use timelog_core::{GSETTINGS_SCHEMA, GtimelogValues, parse_gsettings};

/// How long reading all of the GSettings may take.
const TIMEOUT: Duration = Duration::from_secs(5);

/// How often a running program is checked for being done.
const POLL: Duration = Duration::from_millis(10);

/// The GSettings of gtimelog, as the program `gsettings` prints them. `None`
/// on Windows, without the program, without the settings of gtimelog or if it
/// takes too long.
pub fn read_gsettings() -> Option<GtimelogValues> {
    read_on(std::env::consts::OS, || Command::new("gsettings"), TIMEOUT)
}

/// Whether to ask for GSettings on the operating system `os` (a value of
/// [`std::env::consts::OS`]). On Windows gtimelog keeps nothing there, and
/// starting a program could flash a console window.
fn asks_gsettings(os: &str) -> bool {
    os != "windows"
}

/// [`read_with`] on the operating system `os`: `None` without calling
/// `command` where [`asks_gsettings`] is false.
fn read_on(os: &str, command: impl Fn() -> Command, timeout: Duration) -> Option<GtimelogValues> {
    if !asks_gsettings(os) {
        return None;
    }
    read_with(command, timeout)
}

/// [`read_gsettings`] with the program started by `command`, giving up after
/// `timeout` for all calls together. A program that is still running then is
/// killed, and nothing is returned, not even what was read before.
fn read_with(command: impl Fn() -> Command, timeout: Duration) -> Option<GtimelogValues> {
    let deadline = Instant::now() + timeout;
    let timed_out = Cell::new(false);
    let found = query(&|args| run(command(), args, deadline, &timed_out));
    if timed_out.get() { None } else { found }
}

/// [`read_gsettings`], where `run` runs the program with these arguments and
/// returns what it prints, or `None` if it fails.
fn query(run: &dyn Fn(&[&str]) -> Option<String>) -> Option<GtimelogValues> {
    // Fails if the system does not know the settings of gtimelog.
    run(&["list-keys", GSETTINGS_SCHEMA])?;
    parse_gsettings(&|key| run(&["get", GSETTINGS_SCHEMA, key]))
}

/// What `command` prints when run with `args`, if it succeeds before
/// `deadline`. A program that is not done by then is killed and waited for,
/// and `timed_out` is set, as it is when the deadline has passed already.
fn run(
    mut command: Command,
    args: &[&str],
    deadline: Instant,
    timed_out: &Cell<bool>,
) -> Option<String> {
    if Instant::now() >= deadline {
        timed_out.set(true);
        return None;
    }
    let mut child = command
        .args(args)
        // Without a UTF-8 locale `gsettings` replaces other characters by `?`.
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    // Reading while waiting keeps a full pipe from blocking the program.
    let reader = thread::spawn(move || {
        let mut output = Vec::new();
        let _ = stdout.read_to_end(&mut output);
        output
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
            outcome => {
                // The reader is not joined: it ends when the pipe closes, which
                // a program started by the killed one could keep from happening.
                let _ = child.kill();
                let _ = child.wait();
                timed_out.set(matches!(outcome, Ok(None)));
                return None;
            }
        }
    };
    let output = reader.join().ok()?;
    status
        .success()
        .then(|| String::from_utf8_lossy(&output).into_owned())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[test]
    fn only_windows_does_not_ask() {
        assert!(asks_gsettings("linux"));
        assert!(asks_gsettings("macos"));
        assert!(!asks_gsettings("windows"));
    }

    #[test]
    fn on_windows_no_process_is_started() {
        let started = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&started);
        let found = read_on(
            "windows",
            move || {
                flag.store(true, Ordering::SeqCst);
                Command::new("gsettings")
            },
            Duration::from_secs(10),
        );
        assert_eq!(found, None);
        assert!(!started.load(Ordering::SeqCst));
    }

    #[test]
    fn nothing_is_read_if_the_keys_cannot_be_listed() {
        let calls = RefCell::new(Vec::new());
        let found = query(&|args| {
            calls.borrow_mut().push(args.join(" "));
            None
        });
        assert_eq!(found, None);
        assert_eq!(calls.into_inner(), ["list-keys org.gtimelog"]);
    }

    #[test]
    fn the_keys_are_only_listed_and_read() {
        let calls = RefCell::new(Vec::new());
        let found = query(&|args| {
            calls.borrow_mut().push(args.join(" "));
            match args {
                ["list-keys", _] => Some("settings-migrated\nhours\n".to_string()),
                ["get", _, "settings-migrated"] => Some("true\n".to_string()),
                ["get", _, "hours"] => Some("7.5\n".to_string()),
                _ => None,
            }
        });
        assert_eq!(
            found,
            Some(GtimelogValues {
                hours: Some(7.5),
                ..GtimelogValues::default()
            })
        );
        let calls = calls.into_inner();
        assert_eq!(calls[0], "list-keys org.gtimelog");
        assert!(calls.contains(&"get org.gtimelog virtual-midnight".to_string()));
        for call in &calls[1..] {
            assert!(call.starts_with("get org.gtimelog "), "{call}");
        }
    }

    #[test]
    fn a_missing_program_gives_nothing() {
        let found = read_with(
            || Command::new("/nonexistent/gsettings"),
            Duration::from_secs(10),
        );
        assert_eq!(found, None);
    }

    /// Tests with a shell script in the place of `gsettings`.
    #[cfg(unix)]
    mod with_a_script {
        use std::fs;
        use std::time::Instant;

        use tempfile::TempDir;

        use super::*;

        /// [`read_with`] with `script`, which gets the arguments of `gsettings`.
        fn read(script: &str, timeout: Duration) -> Option<GtimelogValues> {
            let directory = TempDir::new().unwrap();
            let path = directory.path().join("gsettings");
            fs::write(&path, script).unwrap();
            // The shell reads the script. Executing a file that has just been
            // written can fail while other tests start processes.
            read_with(
                move || {
                    let mut command = Command::new("sh");
                    // The locale of whoever runs the tests plays no part.
                    command.arg(&path).env("LC_ALL", "C");
                    command
                },
                timeout,
            )
        }

        const PATIENCE: Duration = Duration::from_secs(10);

        #[test]
        fn what_the_program_prints_is_read() {
            let found = read(
                r#"
case "$1 $2 $3" in
    "list-keys org.gtimelog ") echo hours ;;
    "get org.gtimelog settings-migrated") echo true ;;
    "get org.gtimelog hours") echo 7.5 ;;
    "get org.gtimelog name") echo "'Max'" ;;
    *) exit 1 ;;
esac
"#,
                PATIENCE,
            );
            assert_eq!(
                found,
                Some(GtimelogValues {
                    hours: Some(7.5),
                    name: Some("Max".to_string()),
                    ..GtimelogValues::default()
                })
            );
        }

        #[test]
        fn what_a_failing_call_prints_does_not_count() {
            // Listing the keys fails.
            assert_eq!(read("echo true; exit 1", PATIENCE), None);
            // Reading one of them fails.
            let found = read(
                r#"
case "$1 $3" in
    "get settings-migrated") echo true ;;
    "get hours") echo 7.5; exit 1 ;;
    "get office-hours") echo 8.5 ;;
esac
"#,
                PATIENCE,
            );
            assert_eq!(
                found,
                Some(GtimelogValues {
                    office_hours: Some(8.5),
                    ..GtimelogValues::default()
                })
            );
        }

        #[test]
        fn the_program_is_asked_for_utf8() {
            // In the C locale, `gsettings` replaces what is not ASCII by `?`.
            let found = read(
                r#"
case "$1 $3" in
    "get settings-migrated") echo true ;;
    "get name") echo "'$LC_ALL'" ;;
esac
"#,
                PATIENCE,
            );
            assert_eq!(found.and_then(|v| v.name).as_deref(), Some("C.UTF-8"));
        }

        #[test]
        fn a_program_that_takes_too_long_is_given_up_on() {
            let start = Instant::now();
            // Without the time limit this would give values after 3 seconds.
            let found = read(
                r#"
case "$1 $3" in
    "list-keys ") exec sleep 3 ;;
    "get settings-migrated") echo true ;;
esac
"#,
                Duration::from_millis(100),
            );
            assert_eq!(found, None);
            assert!(start.elapsed() < Duration::from_secs(2));
        }

        #[test]
        fn a_program_that_takes_too_long_is_killed() {
            let directory = TempDir::new().unwrap();
            let pid_file = directory.path().join("pid");
            // `exec` keeps the process id: the one written is the one to kill.
            let script = format!(
                r#"
case "$1" in
    "list-keys") echo $$ > '{}'; exec sleep 3 ;;
esac
"#,
                pid_file.display()
            );
            assert_eq!(read(&script, Duration::from_millis(100)), None);
            let pid = fs::read_to_string(&pid_file).unwrap();
            let alive = Command::new("kill")
                .args(["-0", pid.trim()])
                .stderr(Stdio::null())
                .status()
                .unwrap()
                .success();
            assert!(!alive, "process {} is still running", pid.trim());
        }

        #[test]
        fn a_hang_after_some_answers_gives_nothing() {
            let found = read(
                r#"
case "$1 $3" in
    "list-keys ") echo hours ;;
    "get settings-migrated") echo true ;;
    "get hours") exec sleep 3 ;;
esac
"#,
                Duration::from_millis(500),
            );
            assert_eq!(found, None);
        }

        #[test]
        fn a_large_answer_is_read_whole() {
            let start = Instant::now();
            let found = read(
                r#"
case "$1 $3" in
    "get settings-migrated") echo true ;;
    "get name")
        printf "'"
        head -c 200000 /dev/zero | tr '\0' a
        echo "'"
        ;;
esac
"#,
                PATIENCE,
            );
            assert_eq!(found.and_then(|v| v.name).map(|n| n.len()), Some(200_000));
            assert!(start.elapsed() < PATIENCE);
        }
    }
}
