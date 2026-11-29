//! The state of the log file as last read, for what is computed on every key
//! press. It is only ever shown: appending reads the file afresh.

use std::path::PathBuf;

use timelog_core::{Completion, ParsedLog};

/// The log file at `path` as it was read last, with what completion needs.
#[derive(Clone, Debug)]
pub struct LogCache {
    pub path: PathBuf,
    pub log: ParsedLog,
    pub completion: Completion,
}

impl LogCache {
    /// Keeps `log`, read from `path`, and collects its completion candidates.
    pub fn new(path: PathBuf, log: ParsedLog) -> Self {
        let completion = Completion::new(&log);
        Self {
            path,
            log,
            completion,
        }
    }
}

#[cfg(test)]
mod tests {
    use timelog_core::parse_log;

    use super::*;

    #[test]
    fn the_candidates_are_those_of_the_log() {
        let log = parse_log(b"2026-11-26 08:30: arrived\n2026-11-26 09:15: Mail\n");
        let cache = LogCache::new(PathBuf::from("timelog.txt"), log.clone());
        assert_eq!(cache.path, PathBuf::from("timelog.txt"));
        assert_eq!(cache.log, log);
        assert_eq!(cache.completion.candidates(), ["Mail", "arrived"]);
    }
}
