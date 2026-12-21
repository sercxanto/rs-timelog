//! The commands behind the entry field that are called on every key press.
//! They work on the log file as last read and do not read it again.

use chrono::{Local, NaiveDateTime};
use tauri::State;
use timelog_core::{AtOffice, Footer, FooterSettings, TimeLeft, Totals, footer, format_hhmm};

use crate::commands::{parse_date, read_error};
use crate::dto::{
    AtOfficeView, CommandError, FooterView, HistoryStepView, SuggestionView, TimeLeftView,
    TotalsView,
};
use crate::state::AppState;

/// The most suggestions in the list.
pub const SUGGESTION_LIMIT: usize = 50;

/// The earlier entries that fit what is typed, the most recent first. None
/// while completion is switched off in the settings.
#[tauri::command(async)]
pub fn get_suggestions(
    state: State<'_, AppState>,
    text: String,
) -> Result<Vec<SuggestionView>, CommandError> {
    suggestions(&state, &text)
}

/// Moves `delta` steps from `position` through the earlier entries that start
/// with `typed`.
#[tauri::command(async)]
pub fn browse_history(
    state: State<'_, AppState>,
    typed: String,
    position: u32,
    delta: i32,
) -> Result<HistoryStepView, CommandError> {
    history_step(&state, &typed, position, delta)
}

/// The footer for `date` (`YYYY-MM-DD`) as of now, with `text` being typed in
/// the entry field.
#[tauri::command(async)]
pub fn get_footer(
    state: State<'_, AppState>,
    date: String,
    text: String,
) -> Result<FooterView, CommandError> {
    footer_at(&state, &date, &text, Local::now().naive_local())
}

/// See [`get_suggestions`].
pub(crate) fn suggestions(
    state: &AppState,
    text: &str,
) -> Result<Vec<SuggestionView>, CommandError> {
    let config = state.lock();
    let path = config.active_log_path()?;
    if !config.settings.completion {
        return Ok(Vec::new());
    }
    let found = state
        .with_log(&path, |cache| {
            cache.completion.suggest(text, SUGGESTION_LIMIT)
        })
        .map_err(|error| read_error(&path, &error))?;
    Ok(found
        .into_iter()
        .map(|suggestion| SuggestionView {
            text: suggestion.text,
            label: suggestion.label,
        })
        .collect())
}

/// See [`browse_history`].
pub(crate) fn history_step(
    state: &AppState,
    typed: &str,
    position: u32,
    delta: i32,
) -> Result<HistoryStepView, CommandError> {
    let config = state.lock();
    let path = config.active_log_path()?;
    // Both fit, as `usize` and `isize` have at least 32 bits on the systems
    // supported.
    let position = usize::try_from(position).unwrap_or(usize::MAX);
    let delta = isize::try_from(delta).unwrap_or(0);
    let step = state
        .with_log(&path, |cache| {
            cache.completion.browse_history(typed, position, delta)
        })
        .map_err(|error| read_error(&path, &error))?;
    Ok(HistoryStepView {
        // Never more than the number of entries, which is far below that.
        position: u32::try_from(step.position).unwrap_or(u32::MAX),
        text: step.text,
    })
}

/// See [`get_footer`], as seen at `now`.
pub(crate) fn footer_at(
    state: &AppState,
    date: &str,
    text: &str,
    now: NaiveDateTime,
) -> Result<FooterView, CommandError> {
    let date = parse_date(date)?;
    let config = state.lock();
    let path = config.active_log_path()?;
    let settings = FooterSettings {
        hours: config.settings.hours,
        office_hours: config.settings.office_hours,
        vm: config.settings.virtual_midnight,
    };
    let values = state
        .with_log(&path, |cache| footer(&cache.log, date, now, text, settings))
        .map_err(|error| read_error(&path, &error))?;
    Ok(footer_view(date.to_string(), &values))
}

fn footer_view(date: String, footer: &Footer) -> FooterView {
    FooterView {
        date,
        is_today: footer.is_today,
        day: totals_view(&footer.day),
        week: totals_view(&footer.week),
        week_days: footer.week_days,
        per_day: footer.per_day.as_ref().map(totals_view),
        since_last_minutes: footer.since_last.map(|since| since.num_minutes()),
        time_left: footer.time_left.map(|time_left| match time_left {
            TimeLeft::Left { left, until } => TimeLeftView::Left {
                minutes: left.num_minutes(),
                until: format_hhmm(until.time()),
            },
            TimeLeft::Overtime {
                overtime,
                finished_at,
            } => TimeLeftView::Overtime {
                minutes: overtime.num_minutes(),
                finished_at: format_hhmm(finished_at.time()),
            },
        }),
        at_office: footer.at_office.map(|at_office| match at_office {
            AtOffice::Left { present, left } => AtOfficeView::Left {
                present_minutes: present.num_minutes(),
                minutes: left.num_minutes(),
            },
            AtOffice::Overtime { present, overtime } => AtOfficeView::Overtime {
                present_minutes: present.num_minutes(),
                minutes: overtime.num_minutes(),
            },
        }),
    }
}

fn totals_view(totals: &Totals) -> TotalsView {
    TotalsView {
        work_minutes: totals.work_minutes(),
        slack_minutes: totals.slack_minutes(),
    }
}

#[cfg(test)]
mod tests {
    use crate::dto::MessageCode as Code;
    use std::fs;
    use std::path::Path;

    use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
    use tempfile::TempDir;

    use super::*;
    use crate::state::Config;

    /// State whose settings name `path` as the log file.
    fn state_for(path: &Path) -> AppState {
        let mut config = Config::load(path.with_extension("no-settings"));
        config.first_start = None;
        config.settings.log_file = Some(path.to_path_buf());
        AppState::new(config)
    }

    /// A log file in `directory` with entries of the texts `texts`, in order.
    fn log_with(directory: &TempDir, texts: &[String]) -> AppState {
        let path = directory.path().join("timelog.txt");
        let content: String = texts
            .iter()
            .map(|text| format!("2026-11-26 09:00: {text}\n"))
            .collect();
        fs::write(&path, content).unwrap();
        state_for(&path)
    }

    fn texts(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn suggestions_fit_what_is_typed_and_keep_a_time_correction() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["Projekt A: Review", "Mail", "Pause"]));
        assert_eq!(
            suggestions(&state, "-15 pa").unwrap(),
            [
                SuggestionView {
                    text: "-15 Pause".to_string(),
                    label: "Pause".to_string(),
                },
                SuggestionView {
                    text: "-15 Projekt A: Review".to_string(),
                    label: "Projekt A: Review".to_string(),
                },
            ]
        );
    }

    #[test]
    fn no_suggestions_while_completion_is_off() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["Mail"]));
        state.lock().settings.completion = false;
        assert_eq!(suggestions(&state, "Ma").unwrap(), []);
    }

    #[test]
    fn suggestions_are_limited_to_50() {
        let directory = TempDir::new().unwrap();
        let many: Vec<String> = (0..60).map(|n| format!("Task {n}")).collect();
        let state = log_with(&directory, &many);
        let found = suggestions(&state, "task").unwrap();
        assert_eq!(found.len(), SUGGESTION_LIMIT);
        assert_eq!(SUGGESTION_LIMIT, 50);
        // The most recent first.
        assert_eq!(found[0].label, "Task 59");
    }

    #[test]
    fn a_log_file_that_cannot_be_read_is_named_in_the_error() {
        // A directory cannot be read as a file.
        let directory = TempDir::new().unwrap();
        let state = state_for(directory.path());
        for error in [
            suggestions(&state, "Ma").unwrap_err(),
            history_step(&state, "", 0, 1).unwrap_err(),
        ] {
            assert_eq!(error.message.code, Code::ReadLog);
            assert_eq!(error.message.path.as_deref(), directory.path().to_str());
        }
    }

    #[test]
    fn history_steps_are_sent_as_the_user_interface_expects_them() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["Review", "Mail"]));
        let step = history_step(&state, "", 0, 1).unwrap();
        assert_eq!(
            serde_json::to_value(step).unwrap(),
            serde_json::json!({"position": 1, "text": "Mail"})
        );
        let back = history_step(&state, "", 1, -1).unwrap();
        assert_eq!(
            serde_json::to_value(back).unwrap(),
            serde_json::json!({"position": 0, "text": null})
        );
    }

    #[test]
    fn the_history_keeps_a_time_correction() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["Review", "Mail"]));
        let step = history_step(&state, "-15 R", 0, 1).unwrap();
        assert_eq!(step.text.as_deref(), Some("-15 Review"));
    }
    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(year, month, day)
            .unwrap()
            .and_hms_opt(hour, minute, 0)
            .unwrap()
    }

    #[test]
    fn footer_view_is_sent_as_the_user_interface_expects_it() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["arrived"]));
        let sent = footer_at(&state, "2026-11-26", "", at(2026, 11, 26, 10, 0)).unwrap();
        let sent = serde_json::to_value(sent).unwrap();
        assert_eq!(sent["date"], "2026-11-26");
        assert_eq!(sent["isToday"], true);
        assert_eq!(sent["weekDays"], 1);
        assert_eq!(sent["sinceLastMinutes"], 60);
        assert_eq!(sent["day"]["workMinutes"], 0);
        assert_eq!(
            sent["timeLeft"],
            serde_json::json!({"kind": "left", "minutes": 420, "until": "17:00"})
        );
        assert_eq!(
            sent["atOffice"],
            serde_json::json!({"kind": "left", "presentMinutes": 60, "minutes": 480})
        );
        // A day without any entry in its week.
        let empty = footer_at(&state, "2026-12-10", "", at(2026, 11, 26, 10, 0)).unwrap();
        let empty = serde_json::to_value(empty).unwrap();
        assert_eq!(empty["perDay"], serde_json::Value::Null);
        assert_eq!(empty["sinceLastMinutes"], serde_json::Value::Null);
        assert_eq!(empty["timeLeft"], serde_json::Value::Null);
        assert_eq!(empty["isToday"], false);
    }

    #[test]
    fn footer_sends_overtime_and_the_clock_of_the_day() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["arrived"]));
        // 12:00 is 3 hours after the start; with a goal of 2 hours that is
        // 1 hour over, and the goal was reached at 11:00.
        state.lock().settings.hours = 2.0;
        state.lock().settings.office_hours = 2.0;
        let sent = footer_at(&state, "2026-11-26", "", at(2026, 11, 26, 12, 0)).unwrap();
        let sent = serde_json::to_value(sent).unwrap();
        assert_eq!(
            sent["timeLeft"],
            serde_json::json!({"kind": "overtime", "minutes": 60, "finishedAt": "11:00"})
        );
        assert_eq!(
            sent["atOffice"],
            serde_json::json!({"kind": "overtime", "presentMinutes": 180, "minutes": 60})
        );
    }

    #[test]
    fn footer_refuses_what_is_not_a_date() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["arrived"]));
        let error = footer_at(&state, "tomorrow", "", at(2026, 11, 26, 10, 0)).unwrap_err();
        let expected = crate::commands::log_view_at(
            &state,
            &crate::dto::LogViewRequest {
                date: Some("tomorrow".to_owned()),
                ..Default::default()
            },
            at(2026, 11, 26, 10, 0),
        )
        .unwrap_err();
        assert_eq!(error, expected);
        assert_eq!(error.message.code, Code::InvalidDate);
        assert_eq!(error.message.value.as_deref(), Some("tomorrow"));
    }

    #[test]
    fn footer_uses_the_settings() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["arrived"]));
        let now = at(2026, 11, 26, 10, 0);
        {
            let mut config = state.lock();
            config.settings.hours = 0.0;
            config.settings.office_hours = 0.0;
        }
        let sent = footer_at(&state, "2026-11-26", "", now).unwrap();
        assert_eq!((sent.time_left, sent.at_office), (None, None));
        // With a virtual midnight of 11:00, 10:00 still belongs to the 25th.
        let mut config = state.lock();
        config.settings.hours = 8.0;
        config.settings.virtual_midnight = NaiveTime::from_hms_opt(11, 0, 0).unwrap();
        drop(config);
        let sent = footer_at(&state, "2026-11-26", "", now).unwrap();
        assert!(!sent.is_today);
    }

    #[test]
    fn footer_counts_a_double_star_in_the_text_as_slacking() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["arrived"]));
        let now = at(2026, 11, 26, 10, 0);
        let left = |text| {
            let sent = footer_at(&state, "2026-11-26", text, now).unwrap();
            serde_json::to_value(sent).unwrap()["timeLeft"]["minutes"].clone()
        };
        assert_eq!(left("x"), 420);
        assert_eq!(left("x **"), 480);
    }

    #[test]
    fn footer_comes_from_the_cache() {
        let directory = TempDir::new().unwrap();
        let state = log_with(&directory, &texts(&["arrived"]));
        let now = at(2026, 11, 26, 10, 0);
        let before = footer_at(&state, "2026-11-26", "", now).unwrap();
        // Appended behind the back of the app: not noticed until the day is
        // read again, as the cache is only replaced then.
        let path = state.log_path();
        fs::write(&path, "2026-11-26 09:00: arrived\n2026-11-26 09:30: more\n").unwrap();
        assert_eq!(footer_at(&state, "2026-11-26", "", now).unwrap(), before);
    }

    #[test]
    fn a_footer_for_a_log_file_that_cannot_be_read_names_it() {
        let directory = TempDir::new().unwrap();
        let state = state_for(directory.path());
        let error = footer_at(&state, "2026-11-26", "", at(2026, 11, 26, 10, 0)).unwrap_err();
        assert_eq!(error.message.code, Code::ReadLog);
        assert_eq!(error.message.path.as_deref(), directory.path().to_str());
    }
}
