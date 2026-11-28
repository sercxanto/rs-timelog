//! The commands behind the entry field that are called on every key press.
//! They work on the log file as last read and do not read it again.

use tauri::State;

use crate::commands::read_error;
use crate::dto::{CommandError, HistoryStepView, SuggestionView};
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

/// See [`get_suggestions`].
pub(crate) fn suggestions(
    state: &AppState,
    text: &str,
) -> Result<Vec<SuggestionView>, CommandError> {
    let config = state.lock();
    if !config.settings.completion {
        return Ok(Vec::new());
    }
    let path = config.log_path();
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
    let path = config.log_path();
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

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use tempfile::TempDir;

    use super::*;
    use crate::state::Config;

    /// State whose settings name `path` as the log file.
    fn state_for(path: &Path) -> AppState {
        let mut config = Config::load(path.with_extension("no-settings"));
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
        let start = format!("Could not read {}: ", directory.path().display());
        for error in [
            suggestions(&state, "Ma").unwrap_err(),
            history_step(&state, "", 0, 1).unwrap_err(),
        ] {
            assert!(error.message.starts_with(&start), "{}", error.message);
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
}
