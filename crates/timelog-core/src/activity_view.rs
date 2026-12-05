//! Grouping and searching the activities in a timed window.

use std::collections::BTreeMap;

use chrono::{NaiveDateTime, TimeDelta};

use crate::entry::{EntryKind, split_category};
use crate::language::Language;
use crate::settings::DetailLevel;
use crate::timeline::{TimedEntry, Totals, totals};

/// Time spent on a title or category, with the earliest start in the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityGroup {
    pub label: String,
    pub kind: EntryKind,
    pub first_start: NaiveDateTime,
    pub duration: TimeDelta,
}

/// Work grouped by its original category, or by the absence of a category.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CategoryGroup {
    pub category: Option<String>,
    pub duration: TimeDelta,
}

/// The rows for the selected detail level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActivityRows {
    Chronological(Vec<TimedEntry>),
    Aggregated(Vec<ActivityGroup>),
    Categories(Vec<CategoryGroup>),
}

/// The visible activity rows and the totals of the full window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityView {
    pub rows: ActivityRows,
    pub totals: Totals,
    /// Work and slack matched by an active query, in whole minutes.
    pub matching_minutes: Option<i64>,
}

impl ActivityGroup {
    fn record<K: Ord>(groups: &mut BTreeMap<K, Self>, key: K, label: &str, entry: &TimedEntry) {
        let group = groups.entry(key).or_insert_with(|| Self {
            label: label.to_owned(),
            kind: entry.kind,
            first_start: entry.start,
            duration: TimeDelta::zero(),
        });
        group.first_start = group.first_start.min(entry.start);
        group.duration += entry.duration;
    }
}

/// Groups activities by title, with a separately sorted section for slack.
/// Day starts and ignored entries are omitted.
pub fn group_titles(entries: &[TimedEntry], order: &str) -> Vec<ActivityGroup> {
    let mut work = BTreeMap::new();
    let mut slack = BTreeMap::new();
    for entry in entries.iter().filter(|entry| !entry.is_day_start) {
        let groups = match entry.kind {
            EntryKind::Work => &mut work,
            EntryKind::Slack => &mut slack,
            EntryKind::Ignored => continue,
        };
        ActivityGroup::record(groups, entry.title.as_str(), &entry.title, entry);
    }

    [work, slack]
        .into_iter()
        .flat_map(|groups| {
            let mut groups: Vec<_> = groups.into_values().collect();
            groups.sort_unstable_by(|a, b| match order {
                "name" | "task-list" => a.label.cmp(&b.label),
                "duration" => (a.duration, a.first_start, &a.label).cmp(&(
                    b.duration,
                    b.first_start,
                    &b.label,
                )),
                _ => (a.first_start, &a.label).cmp(&(b.first_start, &b.label)),
            });
            groups
        })
        .collect()
}

/// Groups work by category. Uncategorized work comes first, then named categories
/// in alphabetical order.
pub fn category_groups(entries: &[TimedEntry]) -> Vec<CategoryGroup> {
    let mut groups = BTreeMap::<_, TimeDelta>::new();
    for entry in entries
        .iter()
        .filter(|entry| !entry.is_day_start && entry.kind == EntryKind::Work)
    {
        let (category, _) = split_category(&entry.title);
        *groups.entry(category).or_default() += entry.duration;
    }
    groups
        .into_iter()
        .map(|(category, duration)| CategoryGroup {
            category: category.map(str::to_owned),
            duration,
        })
        .collect()
}

/// Selects activity rows using a case-sensitive search of their visible titles or categories.
pub fn activity_view(
    mut entries: Vec<TimedEntry>,
    detail: DetailLevel,
    order: &str,
    query: &str,
    language: Language,
) -> ActivityView {
    let window_totals = totals(&entries);
    let mut matching_minutes = None;
    let rows = match detail {
        DetailLevel::Chronological => {
            if !query.is_empty() {
                entries.retain(|entry| entry.title.contains(query));
                let matched = totals(&entries);
                matching_minutes = Some((matched.work + matched.slack).num_minutes());
            }
            ActivityRows::Chronological(entries)
        }
        DetailLevel::Grouped => {
            let mut groups = group_titles(&entries, order);
            if !query.is_empty() {
                groups.retain(|group| group.label.contains(query));
                matching_minutes =
                    Some(matching_duration(groups.iter().map(|group| group.duration)));
            }
            ActivityRows::Aggregated(groups)
        }
        DetailLevel::Summary => {
            let mut groups = category_groups(&entries);
            if !query.is_empty() {
                groups.retain(|group| {
                    language
                        .category_label(group.category.as_deref())
                        .contains(query)
                });
                matching_minutes =
                    Some(matching_duration(groups.iter().map(|group| group.duration)));
            }
            ActivityRows::Categories(groups)
        }
    };
    ActivityView {
        rows,
        totals: window_totals,
        matching_minutes,
    }
}

fn matching_duration(durations: impl Iterator<Item = TimeDelta>) -> i64 {
    durations.sum::<TimeDelta>().num_minutes()
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;
    use crate::{
        DEFAULT_VIRTUAL_MIDNIGHT, DetailLevel, EntryKind, TimedEntry, Window, parse_log,
        timed_entries,
    };

    const FIRST_DAY: &str = "\
2026-11-26 08:00: arrived
2026-11-26 08:30: Mail
2026-11-26 09:15: Project: Review -- team
2026-11-26 10:00: Break **
2026-11-26 10:15: Ignored ***
";

    fn week(log: &str) -> Vec<TimedEntry> {
        let vm = DEFAULT_VIRTUAL_MIDNIGHT;
        let date = NaiveDate::from_ymd_opt(2026, 11, 26).unwrap();
        timed_entries(
            &parse_log(log.as_bytes()).entries,
            Window::week(date, vm),
            vm,
        )
    }

    #[test]
    fn a_filter_keeps_the_original_duration() {
        for detail in [DetailLevel::Chronological, DetailLevel::Grouped] {
            for (query, minutes, row_count) in [
                ("Review", 45, 1),
                ("team", 0, 0),
                ("review", 0, 0),
                ("Break", 45, 1),
                (
                    "Ignored",
                    0,
                    usize::from(detail == DetailLevel::Chronological),
                ),
            ] {
                let view =
                    activity_view(week(FIRST_DAY), detail, "start-time", query, Language::En);
                assert_eq!(view.matching_minutes, Some(minutes), "{query}");
                assert_eq!(view.totals.work_minutes(), 75);
                assert_eq!(view.totals.slack_minutes(), 45);
                match view.rows {
                    ActivityRows::Chronological(rows) => assert_eq!(rows.len(), row_count),
                    ActivityRows::Aggregated(rows) => assert_eq!(rows.len(), row_count),
                    ActivityRows::Categories(_) => panic!("expected activities"),
                }
            }
        }
        let view = activity_view(
            week(FIRST_DAY),
            DetailLevel::Chronological,
            "name",
            "",
            Language::En,
        );
        assert_eq!(view.matching_minutes, None);
        let ActivityRows::Chronological(rows) = view.rows else {
            panic!("expected chronological rows");
        };
        assert_eq!(rows.len(), 5);
    }

    #[test]
    fn grouping_skips_each_day_start_and_keeps_work_and_slack_separate() {
        let log = format!(
            "{FIRST_DAY}2026-11-27 08:00: Second day start\n2026-11-27 08:15: Project: Review\n"
        );
        let entries = week(&log);
        let groups = group_titles(&entries, "start-time");
        assert_eq!(
            groups
                .iter()
                .map(|group| (
                    group.label.as_str(),
                    group.kind,
                    group.duration.num_minutes()
                ))
                .collect::<Vec<_>>(),
            [
                ("Mail", EntryKind::Work, 30),
                ("Project: Review", EntryKind::Work, 60),
                ("Break **", EntryKind::Slack, 45)
            ]
        );
        assert_eq!(groups[1].first_start, entries[1].end);

        for (query, minutes) in [("Project", 60), ("Review", 0)] {
            let view = activity_view(
                entries.clone(),
                DetailLevel::Summary,
                "name",
                query,
                Language::En,
            );
            assert_eq!(view.matching_minutes, Some(minutes));
            let ActivityRows::Categories(groups) = view.rows else {
                panic!("expected aggregated rows");
            };
            if query == "Project" {
                assert_eq!(groups.len(), 1);
                assert_eq!(groups[0].category.as_deref(), Some("Project"));
            } else {
                assert!(groups.is_empty());
            }
        }
    }

    #[test]
    fn title_sort_uses_start_and_title_to_break_equal_durations() {
        let entries = week(
            "\
2026-11-26 08:00: arrived
2026-11-26 08:00: Yarrow
2026-11-26 08:00: Zinnia
2026-11-26 08:00: Willow
2026-11-26 08:30: Ivy
2026-11-26 08:45: Cedar
2026-11-26 09:00: Alder
",
        );
        let by_start = ["Ivy", "Willow", "Yarrow", "Zinnia", "Cedar", "Alder"];
        let by_name = ["Alder", "Cedar", "Ivy", "Willow", "Yarrow", "Zinnia"];
        let by_duration = ["Willow", "Yarrow", "Zinnia", "Cedar", "Alder", "Ivy"];
        for (order, expected) in [
            ("start-time", by_start),
            ("name", by_name),
            ("duration", by_duration),
            ("task-list", by_name),
        ] {
            let groups = group_titles(&entries, order);
            assert_eq!(
                groups
                    .iter()
                    .map(|group| group.label.as_str())
                    .collect::<Vec<_>>(),
                expected,
                "{order}"
            );
        }
    }

    #[test]
    fn categories_put_uncategorized_work_first_and_exclude_slack() {
        let entries = week(
            "\
2026-11-26 08:00: arrived
2026-11-26 08:20: Project:
2026-11-26 08:30: Project:Nested:
2026-11-26 08:35: Admin: Email
2026-11-26 08:45: Other work
2026-11-26 09:00: Project: Break **
",
        );
        let groups = category_groups(&entries);
        assert_eq!(
            groups
                .iter()
                .map(|group| (group.category.as_deref(), group.duration.num_minutes()))
                .collect::<Vec<_>>(),
            [(None, 10), (Some("Admin"), 5), (Some("Project"), 30)]
        );
    }
}
