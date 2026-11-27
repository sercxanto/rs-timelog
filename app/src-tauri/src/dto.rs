//! What the commands send to the user interface.
//!
//! `cargo test` writes the TypeScript form of these types to `app/src/bindings`.
//! The user interface only displays them, so everything it shows is computed
//! here already.

use serde::Serialize;
use ts_rs::TS;

/// Everything the main window shows about one virtual day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayView {
    /// The day shown, as `YYYY-MM-DD`.
    pub date: String,
    /// The day before, as `YYYY-MM-DD`.
    pub prev_date: String,
    /// The day after, as `YYYY-MM-DD`.
    pub next_date: String,
    /// Whether the day shown is the current virtual day.
    pub is_today: bool,
    /// The log file the view was read from.
    pub log_path: String,
    /// The entries of the day in the order of time.
    pub entries: Vec<DayEntryView>,
    /// The sums over the day.
    pub totals: TotalsView,
    /// Findings about the whole log file, not only about this day.
    pub diagnostics: Vec<DiagnosticView>,
    /// Why the settings file cannot be used, if it cannot.
    pub settings_error: Option<String>,
}

/// One entry of a day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DayEntryView {
    /// Line number in the file, starting at 1.
    pub line: usize,
    /// End of the activity, as `HH:MM`.
    pub time: String,
    /// How long the activity took, `None` for the entry starting the day.
    pub duration_minutes: Option<i64>,
    /// The whole text of the entry, tags included.
    pub text: String,
    pub kind: EntryKindView,
}

/// How an entry counts towards the totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum EntryKindView {
    Work,
    Slack,
    Ignored,
}

/// Time summed up by kind of entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TotalsView {
    pub work_minutes: i64,
    pub slack_minutes: i64,
}

/// A finding about one line of the log file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiagnosticView {
    /// Line number in the file, starting at 1.
    pub line: usize,
    pub kind: DiagnosticKindView,
    /// The beginning of the line.
    pub text: String,
}

/// What is wrong or unusual about a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DiagnosticKindView {
    InvalidLine,
    OutOfOrder,
    InvalidUtf8,
    ByteOrderMark,
}

/// Why a command failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommandError {
    pub kind: CommandErrorKind,
    /// Says what happened, ready to be shown.
    pub message: String,
}

/// The sort of failure of a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CommandErrorKind {
    /// There is nothing but whitespace to enter.
    EmptyText,
    /// The text to enter does not fit on one line.
    ContainsLineBreak,
    /// A file could not be read or written, or another failure outside the
    /// entry text.
    Io,
}
