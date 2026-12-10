//! Asking this system for the GSettings of gtimelog. Nothing is written.

use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use timelog_core::{GSETTINGS_SCHEMA, GtimelogValues, parse_gsettings};

/// How long reading all of the GSettings may take.
const TIMEOUT: Duration = Duration::from_secs(5);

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
fn read_on(
    os: &str,
    command: impl Fn() -> Command + Send + 'static,
    timeout: Duration,
) -> Option<GtimelogValues> {
    if !asks_gsettings(os) {
        return None;
    }
    read_with(command, timeout)
}

/// [`read_gsettings`] with the program started by `command`, giving up after
/// `timeout`.
fn read_with(
    command: impl Fn() -> Command + Send + 'static,
    timeout: Duration,
) -> Option<GtimelogValues> {
    let (sender, receiver) = mpsc::channel();
    // A program that hangs must not keep the app from starting. It is left
    // behind along with its thread.
    thread::spawn(move || {
        let found = query(&|args| run(command(), args));
        // Nobody listens any more after the time is up.
        let _ = sender.send(found);
    });
    receiver.recv_timeout(timeout).ok().flatten()
}

/// [`read_gsettings`], where `run` runs the program with these arguments and
/// returns what it prints, or `None` if it fails.
fn query(run: &dyn Fn(&[&str]) -> Option<String>) -> Option<GtimelogValues> {
    // Fails if the system does not know the settings of gtimelog.
    run(&["list-keys", GSETTINGS_SCHEMA])?;
    parse_gsettings(&|key| run(&["get", GSETTINGS_SCHEMA, key]))
}

/// What `command` prints when run with `args`, if it succeeds.
fn run(mut command: Command, args: &[&str]) -> Option<String> {
    let output = command
        .args(args)
        // Without a UTF-8 locale `gsettings` replaces other characters by `?`.
        .env("LC_ALL", "C.UTF-8")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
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
    }
}
