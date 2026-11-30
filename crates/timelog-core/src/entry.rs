//! Log entries: what the text of an entry says about it.

use chrono::NaiveDateTime;

/// Separates the title of an entry from its tags.
const TAG_SEPARATOR: &str = " -- ";

/// Markers that belong to the title even when written among the tags,
/// the one taking precedence first.
const MARKERS: [&str; 2] = ["***", "**"];

/// One valid line of the log file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Line number in the file, starting at 1.
    pub line: usize,
    /// End of the activity.
    pub timestamp: NaiveDateTime,
    /// Everything after the timestamp, without surrounding whitespace.
    pub text: String,
}

/// How an entry counts towards the totals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// Counts as work.
    Work,
    /// Time off work, marked with `**`.
    Slack,
    /// Does not count at all, marked with `***`.
    Ignored,
}

/// The text of an entry, separated into title and tags.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitEntry {
    pub title: String,
    pub tags: Vec<String>,
}

/// Splits the text of an entry at the first ` -- ` into title and tags.
///
/// Tags are separated by whitespace and, as in gtimelog, each counts once;
/// they keep the order of their first occurrence. A `***` or else a `**` among
/// them is moved to the end of the title, so that [`classify`] sees it.
pub fn split_entry(text: &str) -> SplitEntry {
    let Some((title, tag_text)) = text.split_once(TAG_SEPARATOR) else {
        return SplitEntry {
            title: text.to_owned(),
            tags: Vec::new(),
        };
    };
    let mut title = title.trim_end().to_owned();
    let mut tags: Vec<String> = Vec::new();
    for tag in tag_text.split_whitespace() {
        if !tags.iter().any(|known| known == tag) {
            tags.push(tag.to_owned());
        }
    }

    let marker = MARKERS
        .iter()
        .find_map(|&marker| tags.iter().position(|tag| tag == marker));
    if let Some(index) = marker {
        title.push(' ');
        title.push_str(&tags.remove(index));
    }
    SplitEntry { title, tags }
}

/// Determines the kind of an entry from the markers anywhere in its title.
pub fn classify(title: &str) -> EntryKind {
    if title.contains("***") {
        EntryKind::Ignored
    } else if title.contains("**") {
        EntryKind::Slack
    } else {
        EntryKind::Work
    }
}

/// Splits a title into its optional category and its activity text.
/// A title ending in `:` without a `: ` separator names a category on its own.
pub fn split_category(title: &str) -> (Option<&str>, &str) {
    if let Some((category, activity)) = title.split_once(": ") {
        (Some(category.trim()), activity.trim())
    } else if title.ends_with(':') {
        let (category, _) = title.split_once(':').expect("a trailing colon is present");
        (Some(category.trim()), "")
    } else {
        (None, title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_tags_after_first_double_dash() {
        assert_eq!(
            split_entry("Projekt A: Review -- urgent team"),
            SplitEntry {
                title: "Projekt A: Review".into(),
                tags: vec!["urgent".into(), "team".into()]
            }
        );
        assert_eq!(split_entry("no tags").tags, Vec::<String>::new());
    }

    #[test]
    fn restores_star_markers_from_tags_into_title() {
        assert_eq!(
            split_entry("Mittag -- ** essen"),
            SplitEntry {
                title: "Mittag **".into(),
                tags: vec!["essen".into()]
            }
        );
        assert_eq!(split_entry("x -- *** a").title, "x ***");
        // Only one marker moves, and *** takes precedence.
        assert_eq!(
            split_entry("a -- *** **"),
            SplitEntry {
                title: "a ***".into(),
                tags: vec!["**".into()]
            }
        );
    }

    #[test]
    fn splits_only_at_first_separator_with_spaces_on_both_sides() {
        let split = split_entry("a -- b -- c");
        assert_eq!(split.title, "a");
        assert_eq!(split.tags, ["b", "--", "c"]);
        for text in ["a--b", "a --b", "a-- b", "a --", "-- b"] {
            let split = split_entry(text);
            assert_eq!((split.title.as_str(), split.tags.len()), (text, 0));
        }
    }

    #[test]
    fn trims_whitespace_before_the_separator_from_title() {
        assert_eq!(split_entry("a   -- b").title, "a");
        assert_eq!(split_entry("a \t -- **").title, "a **");
    }

    #[test]
    fn collapses_duplicate_tags_keeping_first_occurrence_order() {
        assert_eq!(split_entry("a -- y x y x").tags, ["y", "x"]);
        // The repeated marker is one tag, so none of it stays behind.
        assert_eq!(
            split_entry("a -- ** b **"),
            SplitEntry {
                title: "a **".into(),
                tags: vec!["b".into()]
            }
        );
    }

    #[test]
    fn classifies_by_substring_of_title() {
        assert_eq!(classify("Kaffee **"), EntryKind::Slack);
        assert_eq!(classify("Urlaub ***"), EntryKind::Ignored);
        assert_eq!(classify("a***b"), EntryKind::Ignored);
        assert_eq!(classify("Projekt"), EntryKind::Work);
    }

    #[test]
    fn splits_one_level_of_category_using_the_first_applicable_separator() {
        for (title, expected) in [
            ("Project: Review: Notes", (Some("Project"), "Review: Notes")),
            ("Project:   Review", (Some("Project"), "Review")),
            ("Project:", (Some("Project"), "")),
            ("Project:Nested:", (Some("Project"), "")),
            ("Project:Nested: Review", (Some("Project:Nested"), "Review")),
            ("Project:Nested", (None, "Project:Nested")),
        ] {
            assert_eq!(split_category(title), expected, "{title}");
        }
    }
}
