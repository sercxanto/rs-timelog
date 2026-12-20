//! What the commands send to the user interface.
//!
//! `cargo test` writes the TypeScript form of these types to `app/src/bindings`.
//! The user interface only displays them, so everything it shows is computed
//! here already.

use serde::{Deserialize, Serialize};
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
    /// Whether that file is there.
    pub log_file_status: LogFileStatusView,
    /// The entries of the day in the order of time.
    pub entries: Vec<DayEntryView>,
    /// Findings about the whole log file, not only about this day.
    pub diagnostics: Vec<DiagnosticView>,
}

/// The requested selection in the main window.
#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogViewRequest {
    pub date: Option<String>,
    pub period: PeriodView,
    pub detail: Option<DetailLevelView>,
    pub query: String,
    pub refresh: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PeriodView {
    #[default]
    Day,
    Week,
    Month,
}

impl From<PeriodView> for timelog_core::Period {
    fn from(value: PeriodView) -> Self {
        match value {
            PeriodView::Day => Self::Day,
            PeriodView::Week => Self::Week,
            PeriodView::Month => Self::Month,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DetailLevelView {
    Chronological,
    Grouped,
    Summary,
}

impl From<DetailLevelView> for timelog_core::DetailLevel {
    fn from(value: DetailLevelView) -> Self {
        match value {
            DetailLevelView::Chronological => Self::Chronological,
            DetailLevelView::Grouped => Self::Grouped,
            DetailLevelView::Summary => Self::Summary,
        }
    }
}

impl From<timelog_core::DetailLevel> for DetailLevelView {
    fn from(value: timelog_core::DetailLevel) -> Self {
        match value {
            timelog_core::DetailLevel::Chronological => Self::Chronological,
            timelog_core::DetailLevel::Grouped => Self::Grouped,
            timelog_core::DetailLevel::Summary => Self::Summary,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReportStyleView {
    Plain,
    Categorized,
}

impl From<timelog_core::ReportStyle> for ReportStyleView {
    fn from(value: timelog_core::ReportStyle) -> Self {
        match value {
            timelog_core::ReportStyle::Plain => Self::Plain,
            timelog_core::ReportStyle::Categorized => Self::Categorized,
        }
    }
}

/// A complete period as shown by the main window.
#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogView {
    pub anchor_date: String,
    pub follows_today: bool,
    pub previous_date: Option<String>,
    pub next_date: Option<String>,
    pub period_label: String,
    pub detail: DetailLevelView,
    pub report_style: ReportStyleView,
    pub rows: LogRowsView,
    pub totals: TotalsView,
    pub per_day: Option<TotalsView>,
    pub search_totals: Option<SearchTotalsView>,
    pub log_path: String,
    pub log_file_status: LogFileStatusView,
    pub diagnostics: Vec<DiagnosticView>,
    /// Whether archiving old months is turned on in the settings.
    pub archive_enabled: bool,
    /// What archiving would move, if archiving is on and something is due.
    pub archive_due: Option<ArchiveDueView>,
    /// The backup of the log file, if archiving is on and an interrupted
    /// archiving needs the user: nothing is appended until they have dealt with
    /// it.
    pub archive_interrupted: Option<String>,
}

/// A calendar month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct YearMonthView {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
}

impl From<timelog_core::YearMonth> for YearMonthView {
    fn from(value: timelog_core::YearMonth) -> Self {
        Self {
            year: value.year,
            month: value.month,
        }
    }
}

/// The months and the number of entries that archiving would move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveDueView {
    /// The oldest month with entries to archive.
    pub first: YearMonthView,
    /// The newest month with entries to archive.
    pub last: YearMonthView,
    pub entries: usize,
}

impl From<timelog_core::ArchiveDue> for ArchiveDueView {
    fn from(value: timelog_core::ArchiveDue) -> Self {
        Self {
            first: value.first.into(),
            last: value.last.into(),
            entries: value.entries,
        }
    }
}

/// What the confirmation of archiving shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export, rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ArchivePreviewView {
    /// Entries would move into `folder`.
    Due { due: ArchiveDueView, folder: String },
    /// Nothing is old enough; `oldest_kept` is the oldest month that stays in
    /// the log file.
    NothingDue {
        oldest_kept: YearMonthView,
        folder: String,
    },
}

/// What archiving moved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ArchiveResultView {
    /// How many months went to archive files.
    pub months: usize,
    /// How many entries were removed from the log file.
    pub entries: usize,
    pub folder: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum LogRowsView {
    Chronological { sections: Vec<LogDaySectionView> },
    Aggregated { groups: Vec<ActivityGroupView> },
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogDaySectionView {
    pub date: String,
    pub label: String,
    pub entries: Vec<DayEntryView>,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ActivityGroupView {
    pub label: String,
    pub kind: EntryKindView,
    pub duration_minutes: i64,
}

#[derive(Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SearchTotalsView {
    pub matching_minutes: i64,
    pub week_minutes: Option<i64>,
    pub per_day_minutes: i64,
}

/// A report preview for a calendar period or inclusive custom dates.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportRequest {
    pub range: ReportRangeView,
    pub style: Option<ReportStyleView>,
}

#[derive(Debug, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum ReportRangeView {
    Period {
        period: PeriodView,
        date: Option<String>,
    },
    Custom {
        first: String,
        last: String,
    },
}

/// The exact text shown, copied or saved, with a default name for the save dialog.
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ReportView {
    pub text: String,
    pub suggested_file_name: String,
}

impl From<ReportStyleView> for timelog_core::ReportStyle {
    fn from(value: ReportStyleView) -> Self {
        match value {
            ReportStyleView::Plain => Self::Plain,
            ReportStyleView::Categorized => Self::Categorized,
        }
    }
}

/// What came of adding an entry, if it was added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AddEntryResult {
    /// The view of the day the entry belongs to. `None` if the entry was added
    /// but the log file could not be read again afterwards.
    pub view: Option<DayView>,
    /// What is wrong although the entry is in the file, ready to be shown.
    pub problem: Option<String>,
    pub warnings: Vec<MessageView>,
}

/// Whether the log file is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LogFileStatusView {
    Exists,
    /// There is no file yet; the first entry creates it.
    Missing,
    /// The folder for the file is not there, so no entry can be added.
    FolderMissing,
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
    /// Start of the activity, as `HH:MM`.
    pub start_time: String,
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
    NulCharacter,
}

/// A link of the About dialog. The interface names one of these instead of a
/// URL, so it cannot have the system open anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum AboutLinkView {
    /// The project page of rs-timelog.
    Project,
    /// The page of gtimelog, which rs-timelog is inspired by.
    Gtimelog,
}

/// The effective language for UI text, including before settings exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LanguageView {
    En,
    De,
}

impl From<timelog_core::Language> for LanguageView {
    fn from(value: timelog_core::Language) -> Self {
        match value {
            timelog_core::Language::En => Self::En,
            timelog_core::Language::De => Self::De,
        }
    }
}

/// What the user interface shows when the app starts.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum StartupState {
    /// There are no settings yet: the user is to choose the log file.
    FirstStart { info: FirstStartInfo },
    /// Settings must be repaired before the log can be used.
    Recovery {
        path: String,
        error: MessageView,
        language: LanguageView,
    },
    /// The main window.
    Ready { settings: SettingsStatusView },
}

/// What the main window says about the settings, whether or not the log file
/// can be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsStatusView {
    /// Why the settings file cannot be used, if it cannot.
    pub error: Option<String>,
    /// Whether new entries are refused, as the settings file cannot be used and
    /// does not tell which log file to use.
    pub adding_disabled: bool,
    /// The log file in use.
    pub log_path: String,
    pub language: LanguageView,
    pub error_message: Option<MessageView>,
}

/// What the dialog of the first start shows.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FirstStartInfo {
    /// The log files of gtimelog that exist, the preferred one first.
    pub candidates: Vec<String>,
    /// Where to create a log file if there is none to use.
    pub default_new_path: String,
    /// Where the settings come from.
    pub import_source: ImportSourceView,
    /// The file the settings come from, if they come from one.
    pub import_path: Option<String>,
    /// The settings taken over, by the names of gtimelog.
    pub imported_keys: Vec<String>,
    /// Hours of work to reach per day.
    pub hours: f64,
    /// Hours to be present per day.
    pub office_hours: f64,
    /// Time of day at which a new day starts, as `HH:MM`.
    pub virtual_midnight: String,
    pub language: LanguageView,
}

/// Where the settings of the first start come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ImportSourceView {
    /// The GSettings of gtimelog.
    GSettings,
    /// The old settings file of gtimelog.
    Gtimelogrc,
    /// Nothing of gtimelog was found.
    Defaults,
}

/// The log file the user has chosen in the first start.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum FirstStartChoice {
    /// A file that is there already.
    UseExisting { path: String },
    /// A file to create. If there is one already, it is used as it is.
    CreateNew { path: String },
}

/// Language-independent message identifiers used by the frontend catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MessageCode {
    /// An interrupted archiving needs the user, so nothing is appended. `path`
    /// is the backup of the log file.
    AppendArchiveInterrupted,
    AppendEmptyText,
    AppendLineBreak,
    AppendMaybeWritten,
    AppendNotWritten,
    AppendSettingsConflict,
    AppendUtf16,
    AppendVerifyLogPath,
    AppendWrittenNotSynced,
    AppendWrittenNotReread,
    /// Archiving is not turned on in the settings.
    ArchiveDisabled,
    /// The archive folder of the settings cannot be used. `value` is the folder
    /// as configured.
    ArchiveFolderInvalid,
    /// Archiving stopped because the log file changed meanwhile. `path` is the
    /// log file.
    ArchiveChanged,
    /// Archiving stopped before changing anything, as an archive file already
    /// holds entries that are not earlier than the ones to add. `path` is the
    /// archive file; `value` is the latest time in it and the earliest time to
    /// add, as `YYYY-MM-DD HH:MM / YYYY-MM-DD HH:MM`.
    ArchiveOverlap,
    /// An interrupted rewrite of the log file needs the user. `path` is the
    /// backup of the log file.
    ArchiveInterrupted,
    /// Reading or writing failed. `path` is the archive folder, `detail` says
    /// what went wrong.
    ArchiveIo,
    /// The log file has lines that are not entries among those to archive.
    /// `path` is the log file; `value` lists the line numbers.
    ArchiveRefusedInvalid,
    /// Entries are out of order across the months. `path` is the log file;
    /// `value` lists the line numbers.
    ArchiveRefusedUnsorted,
    /// The log file is UTF-16 text. `path` is the log file.
    ArchiveRefusedUtf16,
    FirstStartAlreadyCompleted,
    FirstStartPending,
    FirstStartCreateLog,
    FirstStartNotAbsolute,
    FirstStartNotFile,
    FirstStartOpenSettings,
    FirstStartPathNotUnicode,
    FirstStartSaveSettings,
    FirstStartSettingsAppeared,
    FirstStartUseLog,
    InvalidDate,
    LogMissing,
    LogPathControl,
    LogPathNotAbsolute,
    LogPathNotUnicode,
    OpenLog,
    OpenLogPathNotUnicode,
    OpenSettings,
    OpenLink,
    AutostartStatusRead,
    AutostartChange,
    AutostartTemporaryMac,
    AutostartChangeRollback,
    AutostartRollback,
    PreferenceConflict,
    PreferenceInvalidMidnight,
    PreferenceIo,
    PreferenceValidation,
    ReadLog,
    ReportCopy,
    ReportDialog,
    ReportInvalidRange,
    ReportMissingFileName,
    ReportPathExists,
    ReportPathIsLog,
    ReportSave,
    ReportUseFile,
    SettingsInvalidDocument,
    SettingsInvalidField,
    SettingsLogAlias,
    SettingsLogFileUnclear,
    SettingsRead,
    /// The chosen log file has content but no entries; using it needs a confirmation.
    UnrelatedLogFile,
}

/// The values needed to render a full message, with OS errors as additional details.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MessageView {
    pub code: MessageCode,
    pub path: Option<String>,
    pub value: Option<String>,
    pub detail: Option<String>,
    pub field: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line: Option<usize>,
}

impl MessageView {
    pub fn new(code: MessageCode) -> Self {
        Self {
            code,
            path: None,
            value: None,
            detail: None,
            field: None,
            line: None,
        }
    }

    pub fn with_path(mut self, path: impl std::fmt::Display) -> Self {
        self.path = Some(path.to_string());
        self
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn with_field(mut self, field: impl Into<String>) -> Self {
        self.field = Some(field.into());
        self
    }

    pub fn with_detail(mut self, detail: impl std::fmt::Display) -> Self {
        self.detail = Some(detail.to_string());
        self
    }
}

/// Why a command failed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CommandError {
    pub kind: CommandErrorKind,
    /// Says what happened, ready to be shown.
    pub message: String,
    pub localized: Box<MessageView>,
}

impl CommandError {
    /// A failure of the sort [`CommandErrorKind::Io`].
    pub fn io(message: impl Into<String>, localized: MessageView) -> Self {
        Self {
            kind: CommandErrorKind::Io,
            message: message.into(),
            localized: Box::new(localized),
        }
    }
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
    /// entry text. When an entry was being added, nothing of it was written.
    Io,
    /// Adding the entry failed while writing, and some or all of it may be in
    /// the file.
    MaybeWritten,
}

/// One entry of the list of suggestions for what is typed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SuggestionView {
    /// What the field contains after choosing it: a time correction that was
    /// typed, followed by the earlier entry.
    pub text: String,
    /// The earlier entry, as the list shows it.
    pub label: String,
}

/// Where paging through the earlier entries has got to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct HistoryStepView {
    /// The new position, 0 being the text as it was typed.
    pub position: u32,
    /// What the field shows now, `None` to restore the typed text.
    pub text: Option<String>,
}

/// The footer of the main window for one day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FooterView {
    /// The day the footer is about, as `YYYY-MM-DD`.
    pub date: String,
    /// Whether that day is the current virtual day as of now. The window
    /// showing today switches to the new day once this turns false.
    pub is_today: bool,
    /// The sums over the day.
    pub day: TotalsView,
    /// The sums over the week of the day, from Monday.
    pub week: TotalsView,
    /// Days of the week with at least one entry.
    pub week_days: u32,
    /// The week divided by those days, `None` without any.
    pub per_day: Option<TotalsView>,
    /// Minutes since the last entry of today, if there is one.
    pub since_last_minutes: Option<i64>,
    /// What is left of the working time of today, `None` for other days and
    /// while `hours` is 0.
    pub time_left: Option<TimeLeftView>,
    /// How the time at the office compares with its goal, `None` for other
    /// days and while `office-hours` is 0.
    pub at_office: Option<AtOfficeView>,
}

/// Working time of today against its goal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export, rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum TimeLeftView {
    /// Still to work, and when the goal is reached if work goes on, as `HH:MM`.
    Left { minutes: i64, until: String },
    /// Worked beyond the goal, which was reached at `finished_at` (`HH:MM`).
    Overtime { minutes: i64, finished_at: String },
}

/// Time at the office against its goal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
#[ts(export, rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum AtOfficeView {
    /// Present for `present_minutes`, `minutes` short of the goal.
    Left { present_minutes: i64, minutes: i64 },
    /// Present for `present_minutes`, `minutes` beyond the goal.
    Overtime { present_minutes: i64, minutes: i64 },
}

#[derive(Clone, Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PreferenceValues {
    pub hours: f64,
    pub office_hours: f64,
    pub virtual_midnight: String,
    pub detail_level: DetailLevelView,
    pub log_order: String,
    pub report_style: ReportStyleView,
    pub name: String,
    pub completion: bool,
    pub log_file: Option<String>,
    pub language: Option<String>,
    pub autostart: bool,
    pub close_to_tray: bool,
    pub archive: bool,
    /// The folder for archived months, `None` for the one next to the log file.
    pub archive_folder: Option<String>,
    pub archive_months: u32,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Preferences {
    pub autostart_status: AutostartStatus,
    pub unsupported_language: Option<String>,
    pub revision: u32,
    pub values: PreferenceValues,
    pub settings_path: String,
    pub default_log_path: String,
    /// The archive folder used when `archive_folder` is not set, for the log
    /// file in the saved settings.
    pub default_archive_folder: String,
    pub status: SettingsStatusView,
    pub document_error: Option<String>,
    pub document_error_message: Option<MessageView>,
    pub unknown_keys: Vec<String>,
    pub missing: bool,
}

#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", content = "failure", rename_all = "camelCase")]
#[ts(export)]
pub enum PreferenceError {
    Validation(Box<PreferenceFailure>),
    Conflict(Box<PreferenceFailure>),
    Io(Box<PreferenceFailure>),
    Autostart(Box<AutostartFailure>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PreferenceFailure {
    pub message: String,
    pub localized: MessageView,
}

impl std::fmt::Display for PreferenceFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PreferenceFailure {}

#[derive(Debug, Serialize, TS)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
#[ts(export)]
pub enum AutostartStatus {
    Enabled,
    Disabled,
    Unavailable(MessageView),
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AutostartFailure {
    pub localized: MessageView,
    pub message: String,
    pub status: AutostartStatus,
    pub saved: Option<bool>,
    pub reload_required: bool,
}
