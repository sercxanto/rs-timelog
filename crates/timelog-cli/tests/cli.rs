//! The command line of rs-timelog-cli, run against files in temporary directories.
//!
//! Every invocation names its log file with `--file` or points `GTIMELOG_HOME`
//! at a temporary directory, so that the real log of the user is never touched.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use assert_cmd::cargo::cargo_bin_cmd;
use chrono::{Local, NaiveDateTime, NaiveTime, Timelike};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use timelog_core::{DEFAULT_VIRTUAL_MIDNIGHT, parse_log, virtual_day};

const SAMPLE: &str = "\
2026-11-25 17:00: Projekt A: Abschluss
2026-11-26 01:30: spät noch was
2026-11-26 08:30: arrived
2026-11-26 09:15: Projekt A: Review
2026-11-26 10:00: Mail
2026-11-26 10:20: Kaffee **
2026-11-26 10:30: Urlaubsplanung ***
2026-11-26 11:00: Projekt B
";

/// A temporary directory holding a log file with the given contents.
fn log_file(contents: &[u8]) -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("timelog.txt");
    fs::write(&path, contents).unwrap();
    (dir, path)
}

/// Runs `rs-timelog-cli <command> --file <path> <args>`.
fn run(command: &str, path: &Path, args: &[&str]) -> Output {
    cargo_bin_cmd!("rs-timelog-cli")
        .arg(command)
        .arg("--file")
        .arg(path)
        .args(args)
        .output()
        .unwrap()
}

/// `totals` on the day of the log file, for tests that choose where its output goes.
fn totals_command(path: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rs-timelog-cli"));
    command
        .args(["totals", "--date", "2026-11-26", "--file"])
        .arg(path)
        .args(args);
    command
}

/// Runs `totals` with `stdout` as its standard output.
fn totals_into(stdout: impl Into<Stdio>, path: &Path, args: &[&str]) -> Output {
    totals_command(path, args).stdout(stdout).output().unwrap()
}

/// A pipe nobody reads anymore, as when `head` has seen enough.
fn closed_pipe() -> io::PipeWriter {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    writer
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// Asserts success and returns the JSON printed on stdout.
fn json_of(output: &Output) -> Value {
    assert!(output.status.success(), "{}", stderr(output));
    serde_json::from_str(&stdout(output)).unwrap()
}

fn sums(work_minutes: i64, slack_minutes: i64) -> Value {
    json!({ "work_minutes": work_minutes, "slack_minutes": slack_minutes })
}

/// The local time without seconds, as the log file records it.
fn now_to_the_minute() -> NaiveDateTime {
    let now = Local::now().naive_local();
    now.with_second(0).unwrap().with_nanosecond(0).unwrap()
}

#[test]
fn totals_json_reports_day_week_and_month() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    let output = run("totals", &path, &["--json", "--date", "2026-11-26"]);

    assert_eq!(
        json_of(&output),
        json!({
            "file": path.display().to_string(),
            "date": "2026-11-26",
            "virtual_midnight": "02:00",
            "day": sums(120, 20),
            "week": sums(630, 20),
            "month": sums(630, 20),
            "diagnostics": [],
        })
    );
    assert_eq!(stderr(&output), "");
    assert_eq!(fs::read(&path).unwrap(), SAMPLE.as_bytes());
}

#[test]
fn totals_honour_the_virtual_midnight() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    let output = run(
        "totals",
        &path,
        &[
            "--json",
            "--date",
            "2026-11-26",
            "--virtual-midnight",
            "00:00",
        ],
    );

    let totals = json_of(&output);
    assert_eq!(totals["virtual_midnight"], "00:00");
    assert_eq!(totals["day"], sums(540, 20));
}

#[test]
fn totals_week_and_month_cover_their_own_windows() {
    // Monday the 30th of November and Tuesday the 1st of December share a week.
    let (_dir, path) = log_file(
        b"2026-11-02 08:00: arrived\n2026-11-02 08:01: a\n\
          2026-11-30 08:00: arrived\n2026-11-30 08:10: b\n\
          2026-12-01 08:00: arrived\n2026-12-01 09:40: c\n",
    );

    let totals = json_of(&run("totals", &path, &["--json", "--date", "2026-11-30"]));

    assert_eq!(totals["day"], sums(10, 0));
    assert_eq!(totals["week"], sums(110, 0));
    assert_eq!(totals["month"], sums(11, 0));
}

#[test]
fn totals_text_shows_a_table() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    let output = run("totals", &path, &["--date", "2026-11-26"]);

    assert!(output.status.success(), "{}", stderr(&output));
    let expected = format!(
        "\
File:             {}
Date:             2026-11-26
Virtual midnight: 02:00

         Work  Slacking
Day      2:00      0:20
Week    10:30      0:20
Month   10:30      0:20
",
        path.display()
    );
    assert_eq!(stdout(&output), expected);
    assert_eq!(stderr(&output), "");
}

#[test]
fn totals_text_pads_minutes() {
    let (_dir, path) = log_file(b"2026-11-26 08:00: arrived\n2026-11-26 08:05: a\n");

    let output = run("totals", &path, &["--date", "2026-11-26"]);

    let text = stdout(&output);
    let day = text.lines().find(|line| line.starts_with("Day")).unwrap();
    assert_eq!(
        day.split_whitespace().collect::<Vec<_>>(),
        ["Day", "0:05", "0:00"]
    );
}

#[test]
fn invalid_line_is_reported_on_stderr_without_failing() {
    let (_dir, path) =
        log_file(b"2026-11-26 08:30: arrived\n2026-11-26 09:00: Mail\nnot an entry\n");

    for format in [&[][..], &["--json"]] {
        let output = run(
            "totals",
            &path,
            &[&["--date", "2026-11-26"][..], format].concat(),
        );

        assert_eq!(output.status.code(), Some(0), "{format:?}");
        assert_eq!(
            stderr(&output).lines().collect::<Vec<_>>(),
            ["line 3: invalid-line: not an entry"],
            "{format:?}"
        );
    }
}

#[test]
fn totals_to_a_closed_pipe_exits_quietly() {
    let (_dir, path) = log_file(b"2026-11-26 08:30: arrived\nnot an entry\n");

    let output = totals_into(closed_pipe(), &path, &[]);

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let message = stderr(&output);
    assert!(!message.contains("panicked"), "{message}");
    assert!(
        message.lines().all(|line| line.starts_with("line ")),
        "{message}"
    );
    assert!(message.contains("invalid-line"), "{message}");
}

#[test]
fn json_totals_to_a_closed_pipe_exits_quietly() {
    let (_dir, path) = log_file(b"2026-11-26 08:30: arrived\nnot an entry\n");

    let output = totals_into(closed_pipe(), &path, &["--json"]);

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!(stderr(&output), "line 2: invalid-line: not an entry\n");
}

// As with `2>&1 | head`, where the diagnostics go into the same pipe.
#[test]
fn totals_with_both_outputs_in_a_closed_pipe_exit_quietly() {
    let (_dir, path) = log_file(b"2026-11-26 08:30: arrived\nnot an entry\n");

    for format in [&[][..], &["--json"]] {
        let pipe = closed_pipe();

        let status = totals_command(&path, format)
            .stderr(pipe.try_clone().unwrap())
            .stdout(pipe)
            .status()
            .unwrap();

        assert_eq!(status.code(), Some(0), "{format:?}");
    }
}

#[test]
fn diagnostics_nobody_reads_do_not_keep_the_totals_back() {
    let (_dir, path) = log_file(b"2026-11-26 08:30: arrived\nnot an entry\n");

    let output = totals_command(&path, &["--json"])
        .stderr(closed_pipe())
        .output()
        .unwrap();

    assert_eq!(
        json_of(&output)["diagnostics"],
        json!([{ "line": 2, "kind": "invalid-line" }])
    );
}

#[test]
fn a_failure_nobody_reads_still_fails() {
    let dir = tempdir().unwrap();

    let status = totals_command(&dir.path().join("missing.txt"), &[])
        .stderr(closed_pipe())
        .status()
        .unwrap();

    assert_eq!(status.code(), Some(1));
}

// Only Linux has a device that refuses every write.
#[cfg(target_os = "linux")]
#[test]
fn totals_that_cannot_be_written_fail() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    for format in [&[][..], &["--json"]] {
        let full = fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .unwrap();

        let output = totals_into(full, &path, format);

        assert_eq!(output.status.code(), Some(1), "{format:?}");
        let message = stderr(&output);
        assert!(
            message.starts_with("cannot write the output: "),
            "{format:?}: {message}"
        );
    }
}

#[test]
fn every_kind_of_diagnostic_has_its_name() {
    let (_dir, path) =
        log_file(b"\xEF\xBB\xBF# log\n2026-11-26 09:00: caf\xE9\nfoo\n2026-11-26 08:00: early\n");

    let output = run("totals", &path, &["--json", "--date", "2026-11-26"]);

    assert_eq!(
        json_of(&output)["diagnostics"],
        json!([
            { "line": 1, "kind": "byte-order-mark" },
            { "line": 2, "kind": "invalid-utf8" },
            { "line": 3, "kind": "invalid-line" },
            { "line": 4, "kind": "out-of-order" },
        ])
    );
    assert_eq!(
        stderr(&output).lines().collect::<Vec<_>>(),
        [
            "line 1: byte-order-mark: # log",
            "line 2: invalid-utf8: 2026-11-26 09:00: caf\u{FFFD}",
            "line 3: invalid-line: foo",
            "line 4: out-of-order: 2026-11-26 08:00: early",
        ]
    );
}

#[test]
fn totals_of_a_missing_file_fail() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("missing.txt");

    for format in [&[][..], &["--json"]] {
        let output = run("totals", &path, format);

        assert_eq!(output.status.code(), Some(1), "{format:?}");
        assert_eq!(
            stderr(&output),
            format!("file not found: {}\n", path.display())
        );
        assert_eq!(stdout(&output), "");
        assert!(!path.exists(), "totals must not create the file");
    }
}

#[test]
fn totals_of_an_unreadable_file_name_it() {
    // A directory exists but cannot be read as a file.
    let dir = tempdir().unwrap();

    let output = run("totals", dir.path(), &[]);

    assert_eq!(output.status.code(), Some(1));
    let message = stderr(&output);
    assert!(
        message.starts_with(&format!("cannot read {}: ", dir.path().display())),
        "{message}"
    );
}

#[test]
fn totals_default_to_the_virtual_today() {
    let (_dir, path) = log_file(b"");
    // Just before midnight, so that the virtual day differs from the calendar day.
    let vm = NaiveTime::from_hms_opt(23, 59, 0).unwrap();

    for (args, vm) in [
        (&["--json"][..], DEFAULT_VIRTUAL_MIDNIGHT),
        (&["--json", "--virtual-midnight", "23:59"], vm),
    ] {
        let before = virtual_day(now_to_the_minute(), vm);
        let totals = json_of(&run("totals", &path, args));
        let after = virtual_day(now_to_the_minute(), vm);

        let date = totals["date"].as_str().unwrap();
        assert!(
            [before.to_string(), after.to_string()].contains(&date.to_owned()),
            "{date} is neither {before} nor {after}"
        );
    }
}

#[test]
fn dates_in_years_1_to_9999_are_accepted() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    for date in ["0001-01-01", "9999-12-31"] {
        let totals = json_of(&run("totals", &path, &["--json", "--date", date]));

        assert_eq!(totals["date"], date);
        assert_eq!(totals["month"], sums(0, 0));
    }
}

#[test]
fn other_dates_are_rejected() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    for date in [
        "0000-12-31",
        "-0001-01-01",
        "+10000-01-01",
        // The last day chrono knows, for which the windows cannot be computed.
        "+262142-12-31",
        "26.11.2026",
        "2026-02-30",
        // Not of the shape YYYY-MM-DD, although they can be read as dates.
        "26-11-26",
        "2026-1-5",
        "2026-01-5",
        "2026-1-05",
        "02026-11-26",
        "+2026-11-26",
        " 2026-11-26",
        "2026-11- 6",
        "2026-11-26 11:30",
        "",
    ] {
        let output = run("totals", &path, &[&format!("--date={date}")]);

        // Code 2 is a usage error; a panic would give 101.
        assert_eq!(output.status.code(), Some(2), "{date:?}");
        let message = stderr(&output);
        assert!(
            message.contains("YYYY-MM-DD") && !message.contains("panicked"),
            "{date:?}: {message}"
        );
        assert_eq!(stdout(&output), "");
    }
}

#[test]
fn invalid_virtual_midnight_is_rejected() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    for command in [&["totals"][..], &["append", "Mail"]] {
        let output = run(
            command[0],
            &path,
            &[&["--virtual-midnight", "24:00"][..], &command[1..]].concat(),
        );

        assert_eq!(output.status.code(), Some(2), "{command:?}");
        assert!(stderr(&output).contains("HH:MM"), "{}", stderr(&output));
        assert_eq!(fs::read(&path).unwrap(), SAMPLE.as_bytes());
    }
}

#[test]
fn append_adds_a_line_at_the_end() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    let output = run("append", &path, &["--at", "2026-11-26 11:30", "Mail"]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{SAMPLE}2026-11-26 11:30: Mail\n")
    );
}

#[test]
fn append_starts_a_new_day_according_to_the_virtual_midnight() {
    for (args, separator) in [(&[][..], ""), (&["--virtual-midnight", "00:00"], "\n")] {
        let (_dir, path) = log_file(SAMPLE.as_bytes());

        let output = run(
            "append",
            &path,
            &[args, &["--at", "2026-11-27 01:00", "late"]].concat(),
        );

        assert!(output.status.success(), "{}", stderr(&output));
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            format!("{SAMPLE}{separator}2026-11-27 01:00: late\n"),
            "{args:?}"
        );
    }
}

#[test]
fn append_rejects_a_malformed_time() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    let output = run("append", &path, &["--at", "26.11.2026 11:30", "Mail"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(
        stderr(&output).contains("YYYY-MM-DD HH:MM"),
        "{}",
        stderr(&output)
    );
    assert_eq!(fs::read(&path).unwrap(), SAMPLE.as_bytes());
}

#[test]
fn append_rejects_text_that_cannot_be_an_entry() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    for (text, reason) in [
        ("  ", "the entry text is empty"),
        ("a\nb", "the entry text contains a line break"),
    ] {
        let output = run("append", &path, &[text]);

        assert_eq!(output.status.code(), Some(1), "{text:?}");
        assert_eq!(
            stderr(&output),
            format!("cannot append to {}: {reason}\n", path.display())
        );
        assert_eq!(fs::read(&path).unwrap(), SAMPLE.as_bytes());
    }
}

#[test]
fn append_does_not_mistake_a_mistyped_option_for_text() {
    let (_dir, path) = log_file(SAMPLE.as_bytes());

    let output = run("append", &path, &["--att"]);

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(&path).unwrap(), SAMPLE.as_bytes());
}

#[test]
fn append_defaults_to_the_local_time() {
    let (_dir, path) = log_file(b"");

    let before = now_to_the_minute();
    let output = run("append", &path, &["Mail"]);
    let after = now_to_the_minute();

    assert!(output.status.success(), "{}", stderr(&output));
    let log = parse_log(&fs::read(&path).unwrap());
    assert_eq!(log.entries.len(), 1);
    assert_eq!(log.entries[0].text, "Mail");
    let written = log.entries[0].timestamp;
    assert!(
        (before..=after).contains(&written),
        "{written} is not between {before} and {after}"
    );
}

#[test]
fn file_defaults_to_the_one_of_gtimelog() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("timelog.txt");
    let run_without_file = |args: &[&str]| {
        cargo_bin_cmd!("rs-timelog-cli")
            .env("GTIMELOG_HOME", dir.path())
            .args(args)
            .output()
            .unwrap()
    };

    // Reading comes first: should the variable be ignored, the test fails here,
    // before anything gets appended to the real log of the user.
    let missing = run_without_file(&["totals"]);
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(
        stderr(&missing),
        format!("file not found: {}\n", path.display())
    );

    let appended = run_without_file(&["append", "--at", "2026-11-26 11:30", "Mail"]);
    assert!(appended.status.success(), "{}", stderr(&appended));
    assert_eq!(parse_log(&fs::read(&path).unwrap()).entries.len(), 1);

    let totals = json_of(&run_without_file(&["totals", "--json"]));
    assert_eq!(totals["file"], path.display().to_string());
}

#[test]
fn help_names_the_default_virtual_midnight() {
    // clap cannot build the help text from a `NaiveTime`, so the text is kept in step here.
    let expected = format!(
        "[default: {}]",
        timelog_core::format_hhmm(DEFAULT_VIRTUAL_MIDNIGHT)
    );
    for command in ["totals", "append"] {
        let output = cargo_bin_cmd!("rs-timelog-cli")
            .args([command, "--help"])
            .output()
            .unwrap();
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains(&expected), "{command}: {help}");
    }
}
