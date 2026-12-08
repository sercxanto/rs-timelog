//! Domain logic of rs-timelog, independent of any user interface.

pub mod activity_view;
pub mod append;
pub mod archive;
pub mod completion;
pub mod correction;
pub mod entry;
pub mod footer;
pub mod gtimelog_import;
pub mod language;
pub mod parse;
pub mod paths;
pub mod report;
pub mod settings;
pub mod time;
pub mod timeline;

pub use activity_view::{
    ActivityGroup, ActivityRows, ActivityView, CategoryGroup, activity_view, category_groups,
    group_titles,
};
pub use append::{AppendError, append_text, platform_line_ending};
pub use archive::{
    ArchiveDue, ArchiveMonth, ArchivePlan, ArchiveRefusal, YearMonth, archive_cutoff, archive_due,
    oldest_kept_month, plan_archive,
};
pub use completion::{COMPLETION_LIMIT, Completion, HistoryStep, Suggestion};
pub use correction::{Corrected, apply_correction, split_correction_prefix};
pub use entry::{Entry, EntryKind, SplitEntry, classify, split_category, split_entry};
pub use footer::{AtOffice, Footer, FooterSettings, TimeLeft, footer};
pub use gtimelog_import::{GSETTINGS_SCHEMA, GtimelogValues, parse_gsettings, parse_gtimelogrc};
pub use language::Language;
pub use parse::{Diagnostic, DiagnosticKind, LineEnding, ParsedLog, parse_log};
pub use paths::{
    Env, GtimelogDirs, LOG_FILE_NAME, RC_FILE_NAME, default_new_log_path, expand_tilde,
    gtimelog_dirs, known_log_locations,
};
pub use report::{Report, ReportError, ReportRange, render_report};
pub use settings::{
    ARCHIVE_FOLDER_NAME, DEFAULT_ARCHIVE_MONTHS, DetailLevel, LogFileEntry, ReportStyle, Settings,
    SettingsError, salvage_log_file,
};
pub use time::{
    DEFAULT_VIRTUAL_MIDNIGHT, DateRange, Direction, Period, Window, format_hhmm, format_timestamp,
    parse_hhmm, parse_timestamp, virtual_day,
};
pub use timeline::{TimedEntry, Totals, timed_entries, totals};
