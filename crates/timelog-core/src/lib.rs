//! Domain logic of rs-timelog, independent of any user interface.

pub mod entry;
pub mod parse;
pub mod time;

pub use entry::{Entry, EntryKind, SplitEntry, classify, split_entry};
pub use parse::{Diagnostic, DiagnosticKind, LineEnding, ParsedLog, parse_log};
pub use time::{
    DEFAULT_VIRTUAL_MIDNIGHT, Window, format_hhmm, format_timestamp, parse_hhmm, parse_timestamp,
    virtual_day,
};
