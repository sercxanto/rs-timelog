//! Completion candidates, the subsequence search over them and the history
//! paging of the entry field.

use std::collections::HashSet;

use crate::correction::split_correction_prefix;
use crate::parse::ParsedLog;

/// The most candidates kept for completion.
pub const COMPLETION_LIMIT: usize = 1000;

/// What the entry field offers while typing, built from a parsed log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Completion {
    /// The whole texts of the entries, tags included, without duplicates, the
    /// most recently used first; at most [`COMPLETION_LIMIT`].
    candidates: Vec<String>,
    /// The texts of all entries in the order of the entries, duplicates
    /// included.
    history: Vec<String>,
}

/// One entry of the list of suggestions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    /// What the field contains after choosing this suggestion: a time
    /// correction prefix that was typed, followed by the earlier entry.
    pub text: String,
    /// The earlier entry, as shown in the list.
    pub label: String,
}

/// The result of paging through the history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryStep {
    /// The new position in the history, 0 being the text as it was typed.
    pub position: usize,
    /// What the field shows now, `None` to restore the typed text.
    pub text: Option<String>,
}

impl Completion {
    /// Collects the candidates and the history from the entries of `log`.
    pub fn new(log: &ParsedLog) -> Self {
        let history: Vec<String> = log.entries.iter().map(|e| e.text.clone()).collect();
        let mut seen: HashSet<&str> = HashSet::new();
        let candidates = history
            .iter()
            .rev()
            .filter(|text| seen.insert(text.as_str()))
            .take(COMPLETION_LIMIT)
            .cloned()
            .collect();
        Self {
            candidates,
            history,
        }
    }

    /// The candidates, the most recently used first.
    pub fn candidates(&self) -> &[String] {
        &self.candidates
    }

    /// The candidates that contain the characters of `typed` in this order,
    /// ignoring case, each one at a place of its own, at most `limit` of them.
    /// A time correction prefix of `typed` is not searched for but kept in
    /// front of each suggestion. Nothing is suggested without text after it.
    pub fn suggest(&self, typed: &str, limit: usize) -> Vec<Suggestion> {
        let (prefix, rest) = split_correction_prefix(typed);
        if rest.is_empty() {
            return Vec::new();
        }
        let needle: Vec<char> = rest.to_lowercase().chars().collect();
        self.candidates
            .iter()
            .filter(|candidate| is_subsequence(&needle, candidate))
            .take(limit)
            .map(|candidate| Suggestion {
                text: format!("{prefix}{candidate}"),
                label: candidate.clone(),
            })
            .collect()
    }

    /// Moves `delta` steps through the history, from `position`, where 0 is
    /// the text `typed` as it was before paging started. Only entries that
    /// start with `typed` (without a time correction prefix, which is kept)
    /// take part, with case, and consecutive equal texts count once.
    /// Position `k` is the `k`-th most recent of them.
    pub fn browse_history(&self, typed: &str, position: usize, delta: isize) -> HistoryStep {
        let (prefix, rest) = split_correction_prefix(typed);
        let mut matches: Vec<&str> = Vec::new();
        for text in self.history.iter().map(String::as_str) {
            if text.starts_with(rest) && matches.last() != Some(&text) {
                matches.push(text);
            }
        }
        let new_position = position.saturating_add_signed(delta).min(matches.len());
        let text = match new_position {
            0 => None,
            k => Some(format!("{prefix}{}", matches[matches.len() - k])),
        };
        HistoryStep {
            position: new_position,
            text,
        }
    }
}

/// Whether `needle` occurs in `candidate`, ignoring case, as a subsequence
/// that uses each place of the candidate at most once.
fn is_subsequence(needle: &[char], candidate: &str) -> bool {
    let mut wanted = needle.iter();
    let mut next = wanted.next();
    for c in candidate.to_lowercase().chars() {
        match next {
            None => break,
            Some(&n) if n == c => next = wanted.next(),
            Some(_) => {}
        }
    }
    next.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_log;

    /// A completion over entries with the given texts, in this order.
    fn completion(texts: &[&str]) -> Completion {
        let mut log = String::new();
        for text in texts {
            log.push_str(&format!("2026-11-26 09:00: {text}\n"));
        }
        Completion::new(&parse_log(log.as_bytes()))
    }

    fn texts(suggestions: &[Suggestion]) -> Vec<&str> {
        suggestions.iter().map(|s| s.text.as_str()).collect()
    }

    #[test]
    fn candidates_are_unique_and_most_recent_first() {
        assert_eq!(
            completion(&["a", "b", "a", "c"]).candidates(),
            ["c", "a", "b"]
        );
    }

    #[test]
    fn keeps_the_latest_1000_candidates() {
        let owned: Vec<String> = (0..=COMPLETION_LIMIT)
            .map(|n| format!("task {n}"))
            .collect();
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let c = completion(&refs);
        assert_eq!(c.candidates().len(), COMPLETION_LIMIT);
        assert_eq!(c.candidates()[0], "task 1000");
        assert_eq!(c.candidates()[COMPLETION_LIMIT - 1], "task 1");
        assert!(!c.candidates().contains(&"task 0".to_owned()));
    }

    #[test]
    fn suggests_by_subsequence_ignoring_case() {
        let c = completion(&["Überstunden", "Kaffee **", "Mail", "Projekt A: Review"]);
        assert_eq!(texts(&c.suggest("pjr", 10)), ["Projekt A: Review"]);
        assert_eq!(texts(&c.suggest("MAIL", 10)), ["Mail"]);
        assert_eq!(texts(&c.suggest("üb", 10)), ["Überstunden"]);
        assert!(c.suggest("xyz", 10).is_empty());
    }

    #[test]
    fn each_typed_character_needs_its_own_place() {
        let c = completion(&["Mail", "Kaffee **"]);
        assert!(c.suggest("ll", 10).is_empty());
        assert!(c.suggest("aa", 10).is_empty());
        assert_eq!(texts(&c.suggest("ff", 10)), ["Kaffee **"]);
    }

    #[test]
    fn keeps_a_correction_prefix() {
        let c = completion(&["Mail"]);
        assert_eq!(
            c.suggest("-15 mai", 10),
            [Suggestion {
                text: "-15 Mail".to_owned(),
                label: "Mail".to_owned()
            }]
        );
    }

    #[test]
    fn suggests_nothing_without_text_after_the_prefix() {
        let c = completion(&["Mail"]);
        assert!(c.suggest("", 10).is_empty());
        assert!(c.suggest("-15 ", 10).is_empty());
    }

    #[test]
    fn suggestions_are_limited() {
        let owned: Vec<String> = (0..10).map(|n| format!("task {n}")).collect();
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        let c = completion(&refs);
        assert_eq!(texts(&c.suggest("task", 3)), ["task 9", "task 8", "task 7"]);
    }

    #[test]
    fn pages_back_through_entries_starting_with_the_text() {
        let c = completion(&["Mail", "Review", "Mail", "Mail", "Mittag"]);
        let step = |position, delta| c.browse_history("M", position, delta);
        let to = |position, text: Option<&str>| HistoryStep {
            position,
            text: text.map(str::to_owned),
        };
        assert_eq!(step(0, 1), to(1, Some("Mittag")));
        assert_eq!(step(1, 1), to(2, Some("Mail")));
        assert_eq!(step(2, 1), to(2, Some("Mail")));
        assert_eq!(step(2, -1), to(1, Some("Mittag")));
        assert_eq!(step(1, -1), to(0, None));
        assert_eq!(step(0, -1), to(0, None));
    }

    #[test]
    fn pages_case_sensitively() {
        let c = completion(&["Mail", "Mittag"]);
        assert_eq!(
            c.browse_history("m", 0, 1),
            HistoryStep {
                position: 0,
                text: None
            }
        );
    }

    #[test]
    fn pages_with_a_correction_prefix() {
        let c = completion(&["Mail", "Mittag"]);
        assert_eq!(
            c.browse_history("-15 Mi", 0, 1),
            HistoryStep {
                position: 1,
                text: Some("-15 Mittag".to_owned())
            }
        );
    }

    #[test]
    fn pages_through_nothing_in_an_empty_log() {
        let c = completion(&[]);
        assert_eq!(
            c.browse_history("", 0, 1),
            HistoryStep {
                position: 0,
                text: None
            }
        );
    }
}
