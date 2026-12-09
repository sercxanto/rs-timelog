//! `rs-timelog-cli`: prints the totals of a log file, to compare them with
//! those of gtimelog, and appends entries to it.

use std::fmt::Display;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime};
use clap::{Args, Parser, Subcommand};
use serde_json::{Value, json};
use timelog_core::{
    DEFAULT_VIRTUAL_MIDNIGHT, DiagnosticKind, Env, LOG_FILE_NAME, Totals, Window, format_hhmm,
    gtimelog_dirs, parse_hhmm, parse_timestamp, timed_entries, totals, virtual_day,
};
use timelog_file::{append_entry, read_log};

/// Totals and new entries for a gtimelog log file.
#[derive(Parser)]
#[command(name = "rs-timelog-cli")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the totals of a day, its week and its month
    Totals {
        #[command(flatten)]
        log: LogArgs,
        /// Day to report [default: today, according to the virtual midnight]
        #[arg(long, value_name = "YYYY-MM-DD", value_parser = date_arg)]
        date: Option<NaiveDate>,
        /// Print JSON instead of a table
        #[arg(long)]
        json: bool,
    },
    /// Append an entry to the log file
    Append {
        #[command(flatten)]
        log: LogArgs,
        /// Current time, from which a time correction at the start of the text counts [default: now, in local time]
        #[arg(long, value_name = "YYYY-MM-DD HH:MM", value_parser = timestamp_arg)]
        at: Option<NaiveDateTime>,
        /// Text of the entry
        text: String,
    },
}

/// The options every command has.
#[derive(Args)]
struct LogArgs {
    /// Log file [default: the timelog.txt gtimelog would use]
    #[arg(long, value_name = "PATH")]
    file: Option<PathBuf>,
    /// Time of day at which a new day starts [default: 02:00]
    #[arg(long, value_name = "HH:MM", value_parser = time_of_day_arg)]
    virtual_midnight: Option<NaiveTime>,
}

impl LogArgs {
    fn path(&self) -> Result<PathBuf, String> {
        self.file.clone().map_or_else(default_log_path, Ok)
    }

    fn virtual_midnight(&self) -> NaiveTime {
        self.virtual_midnight.unwrap_or(DEFAULT_VIRTUAL_MIDNIGHT)
    }
}

/// Why a command ended early.
enum Failure {
    /// What to tell the user.
    Message(String),
    /// The reader of the output has gone, as `head` does, which is no error.
    BrokenPipe,
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

/// A failure to write the output.
fn cannot_write(error: io::Error) -> Failure {
    if error.kind() == io::ErrorKind::BrokenPipe {
        Failure::BrokenPipe
    } else {
        Failure::Message(format!("cannot write the output: {error}"))
    }
}

/// Writes a line to stderr. Unlike `eprintln!` it does not panic if that cannot
/// be done, and then there is nowhere left to say so.
fn report(line: impl Display) {
    let _ = writeln!(io::stderr(), "{line}");
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) | Err(Failure::BrokenPipe) => ExitCode::SUCCESS,
        Err(Failure::Message(message)) => {
            report(message);
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<(), Failure> {
    match command {
        Command::Totals { log, date, json } => {
            let vm = log.virtual_midnight();
            let date = date.unwrap_or_else(|| virtual_day(now(), vm));
            print_totals(&log.path()?, date, vm, json, &mut io::stdout().lock())
        }
        Command::Append { log, at, text } => {
            let path = log.path()?;
            let at = at.unwrap_or_else(now);
            append_entry(&path, at, &text, log.virtual_midnight())
                .map_err(|error| format!("cannot append to {}: {error}", path.display()).into())
        }
    }
}

/// Writes the totals around `date` to `out`, and the diagnostics of the file to stderr.
fn print_totals(
    path: &Path,
    date: NaiveDate,
    vm: NaiveTime,
    as_json: bool,
    out: &mut impl Write,
) -> Result<(), Failure> {
    let cannot_read = |error: io::Error| format!("cannot read {}: {error}", path.display());
    // `read_log` takes a missing file for an empty one.
    if !path.try_exists().map_err(cannot_read)? {
        return Err(format!("file not found: {}", path.display()).into());
    }
    let log = read_log(path).map_err(cannot_read)?;
    for found in &log.diagnostics {
        let kind = kind_name(found.kind);
        report(format_args!("line {}: {kind}: {}", found.line, found.text));
    }

    let sum = |window| totals(&timed_entries(&log.entries, window, vm));
    let day = sum(Window::day(date, vm));
    let week = sum(Window::week(date, vm));
    let month = sum(Window::month(date, vm));
    let file = path.display().to_string();
    let vm = format_hhmm(vm);

    if as_json {
        let diagnostics: Vec<Value> = log
            .diagnostics
            .iter()
            .map(|found| json!({ "line": found.line, "kind": kind_name(found.kind) }))
            .collect();
        let report = json!({
            "file": file,
            "date": date.to_string(),
            "virtual_midnight": vm,
            "day": totals_json(day),
            "week": totals_json(week),
            "month": totals_json(month),
            "diagnostics": diagnostics,
        });
        writeln!(out, "{report}").map_err(cannot_write)?;
    } else {
        writeln!(out, "File:             {file}").map_err(cannot_write)?;
        writeln!(out, "Date:             {date}").map_err(cannot_write)?;
        writeln!(out, "Virtual midnight: {vm}").map_err(cannot_write)?;
        writeln!(out).map_err(cannot_write)?;
        print_row(out, "", "Work", "Slacking")?;
        for (period, sums) in [("Day", day), ("Week", week), ("Month", month)] {
            print_row(
                out,
                period,
                &hours_and_minutes(sums.work_minutes()),
                &hours_and_minutes(sums.slack_minutes()),
            )?;
        }
    }
    out.flush().map_err(cannot_write)
}

fn print_row(out: &mut impl Write, period: &str, work: &str, slack: &str) -> Result<(), Failure> {
    writeln!(out, "{period:<5}{work:>8}{slack:>10}").map_err(cannot_write)
}

/// Formats a number of minutes, which must not be negative, as `H:MM`.
fn hours_and_minutes(minutes: i64) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

fn totals_json(sums: Totals) -> Value {
    json!({
        "work_minutes": sums.work_minutes(),
        "slack_minutes": sums.slack_minutes(),
    })
}

/// The name of a kind of diagnostic in the output.
fn kind_name(kind: DiagnosticKind) -> &'static str {
    match kind {
        DiagnosticKind::InvalidLine => "invalid-line",
        DiagnosticKind::OutOfOrder => "out-of-order",
        DiagnosticKind::InvalidUtf8 => "invalid-utf8",
        DiagnosticKind::ByteOrderMark => "byte-order-mark",
        DiagnosticKind::NulCharacter => "nul-character",
    }
}

/// The current local time.
fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

/// The log file gtimelog would use.
fn default_log_path() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or("cannot find the home directory, please use --file")?;
    let env = Env {
        var: &|name| std::env::var_os(name),
        home: &home,
        is_dir: &Path::is_dir,
    };
    Ok(gtimelog_dirs(&env).data_dir.join(LOG_FILE_NAME))
}

fn date_arg(value: &str) -> Result<NaiveDate, &'static str> {
    // chrono also reads shorter and longer numbers, and would take the year of
    // `26-11-26` for the year 26.
    let shaped = value.len() == 10
        && value.bytes().enumerate().all(|(at, byte)| match at {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    shaped
        .then(|| NaiveDate::parse_from_str(value, "%Y-%m-%d").ok())
        .flatten()
        // The years a log file can name, which chrono's year 0 is none of.
        .filter(|date| date.year() >= 1)
        .ok_or("expected a date YYYY-MM-DD in the years 1 to 9999")
}

fn timestamp_arg(value: &str) -> Result<NaiveDateTime, &'static str> {
    parse_timestamp(value).ok_or("expected a time YYYY-MM-DD HH:MM")
}

fn time_of_day_arg(value: &str) -> Result<NaiveTime, &'static str> {
    parse_hhmm(value).ok_or("expected a time of day HH:MM")
}
