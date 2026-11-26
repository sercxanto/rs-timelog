//! Domain logic of rs-timelog, independent of any user interface.

pub mod time;

pub use time::{
    DEFAULT_VIRTUAL_MIDNIGHT, Window, format_hhmm, format_timestamp, parse_hhmm, parse_timestamp,
    virtual_day,
};
