//! Report commands and file export.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tempfile::NamedTempFile;
use timelog_core::{DateRange, ReportRange, render_report, virtual_day};
use unicode_normalization::UnicodeNormalization;

use crate::commands::{now, parse_date, read_error};
use crate::dto::{
    CommandError, MessageCode as Code, MessageView, ReportRangeView, ReportRequest, ReportView,
};
use crate::state::AppState;

#[tauri::command(async)]
pub fn get_report(
    state: State<'_, AppState>,
    request: ReportRequest,
) -> Result<ReportView, CommandError> {
    report_at(&state, request, now())
}

pub(crate) fn report_at(
    state: &AppState,
    request: ReportRequest,
    now: NaiveDateTime,
) -> Result<ReportView, CommandError> {
    let config = state.lock();
    let path = config.active_log_path()?;
    let settings = &config.settings;
    let vm = settings.virtual_midnight;
    let style = request.style.map_or(settings.report_style, Into::into);
    let range = match request.range {
        ReportRangeView::Period { period, date } => ReportRange::Period {
            period: period.into(),
            anchor: date
                .as_deref()
                .map_or(Ok(virtual_day(now, vm)), parse_date)?,
        },
        ReportRangeView::Custom { first, last } => {
            let first = parse_date(&first)?;
            let last = parse_date(&last)?;
            if first > last {
                return Err(CommandError::failed(MessageView::new(
                    Code::ReportInvalidRange,
                )));
            }
            ReportRange::Custom(DateRange { first, last })
        }
    };
    let log = state
        .read_fresh(&path)
        .map_err(|error| read_error(&path, &error))?;
    let report = render_report(
        &log.entries,
        range,
        vm,
        style,
        &settings.name,
        config.language(),
    )
    .map_err(|_| CommandError::failed(MessageView::new(Code::ReportInvalidRange)))?;
    Ok(ReportView {
        text: report.text,
        suggested_file_name: report.suggested_file_name,
    })
}

#[tauri::command(async)]
pub fn copy_report(app: AppHandle, text: String) -> Result<(), CommandError> {
    app.clipboard().write_text(text).map_err(|error| {
        CommandError::failed(MessageView::new(Code::ReportCopy).with_detail(error))
    })
}

#[tauri::command]
pub async fn save_report(
    app: AppHandle,
    state: State<'_, AppState>,
    report: ReportView,
) -> Result<bool, CommandError> {
    let language = {
        let config = state.lock();
        config.active_log_path()?;
        config.language()
    };
    let (title, filter) = match language {
        timelog_core::Language::En => ("Save report", "Text files"),
        timelog_core::Language::De => ("Bericht speichern", "Textdateien"),
    };
    let dialog = tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_title(title)
            .add_filter(filter, &["txt"])
            .set_file_name(report.suggested_file_name);
        if let Some(window) = app.get_webview_window(crate::MAIN_WINDOW_LABEL) {
            dialog = dialog.set_parent(&window);
        }
        dialog.blocking_save_file()
    })
    .await
    .map_err(|error| {
        CommandError::failed(MessageView::new(Code::ReportDialog).with_detail(error))
    })?;
    let path = dialog
        .map(|file| file.into_path())
        .transpose()
        .map_err(|error| {
            CommandError::failed(MessageView::new(Code::ReportUseFile).with_detail(error))
        })?;
    export_report(&state, path, &report.text)
}

/// Writes the complete preview beside its destination and publishes it under a free name.
pub(crate) fn export_report(
    state: &AppState,
    path: Option<PathBuf>,
    text: &str,
) -> Result<bool, CommandError> {
    let Some(path) = path else {
        return Ok(false);
    };
    // The picker has closed. Keep settings stable through publication.
    let config = state.lock();
    let active_log = config.active_log_path()?;
    let failed = |error: io::Error| {
        CommandError::failed(
            MessageView::new(Code::ReportSave)
                .with_path(path.display())
                .with_detail(error),
        )
    };
    let file_name = path
        .file_name()
        .ok_or_else(|| CommandError::failed(MessageView::new(Code::ReportMissingFileName)))?;
    let folder = fs::canonicalize(parent_folder(&path)).map_err(&failed)?;
    let destination = folder.join(file_name);

    if is_log_path(&destination, active_log).map_err(&failed)? {
        return Err(CommandError::failed(
            MessageView::new(Code::ReportPathIsLog).with_path(path.display()),
        ));
    }
    let mut temp = NamedTempFile::new_in(&folder).map_err(&failed)?;
    temp.write_all(text.as_bytes()).map_err(&failed)?;
    temp.persist_noclobber(&destination).map_err(|error| {
        if error.error.kind() == io::ErrorKind::AlreadyExists {
            CommandError::failed(MessageView::new(Code::ReportPathExists).with_path(path.display()))
        } else {
            failed(error.error)
        }
    })?;
    Ok(true)
}

fn parent_folder(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

/// Compare the resolved parents and follow log links even if their final target is absent.
pub(crate) fn is_log_path(destination: &Path, mut log_path: PathBuf) -> io::Result<bool> {
    for _ in 0..40 {
        let Some(name) = log_path.file_name() else {
            return Ok(false);
        };
        let parent = match fs::canonicalize(parent_folder(&log_path)) {
            Ok(parent) => parent,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        let path = parent.join(name);
        if paths_match(destination, &path)? {
            return Ok(true);
        }
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_symlink() => {
                log_path = parent.join(fs::read_link(path)?);
            }
            Ok(_) => return Ok(false),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("too many symbolic links at the log path"))
}

/// Filesystem name matching can fold case and Unicode even when the path is unused.
fn paths_match(left: &Path, right: &Path) -> io::Result<bool> {
    if left == right {
        return Ok(true);
    }
    let left_name = comparable_name(left);
    let right_name = comparable_name(right);
    let equal_names = left_name
        .nfd()
        .flat_map(char::to_lowercase)
        .flat_map(char::to_uppercase)
        .eq(right_name
            .nfd()
            .flat_map(char::to_lowercase)
            .flat_map(char::to_uppercase));
    if !equal_names {
        return Ok(false);
    }
    let left_parent = parent_folder(left);
    let right_parent = parent_folder(right);
    if left_parent == right_parent {
        Ok(true)
    } else {
        same_file::is_same_file(left_parent, right_parent)
    }
}

fn comparable_name(path: &Path) -> std::borrow::Cow<'_, str> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    if cfg!(windows) {
        // Win32 accepts trailing dots/spaces and alternate streams on the same file.
        return name
            .split(':')
            .next()
            .unwrap_or_default()
            .trim_end_matches(['.', ' '])
            .to_owned()
            .into();
    }
    name
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;
    use timelog_core::Settings;

    use super::*;
    use crate::state::Config;

    fn state(directory: &Path, path: PathBuf) -> AppState {
        AppState::new(Config {
            settings: Settings {
                log_file: Some(path),
                ..Settings::default()
            },
            settings_path: directory.join("settings.toml"),
            settings_error: None,
            previous_log_path: None,
            first_start: None,
        })
    }

    #[test]
    fn failed_report_discards_cache() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("timelog.txt");
        fs::write(&path, "").unwrap();
        let state = state(dir.path(), path.clone());
        state.with_log(&path, |_| ()).unwrap();
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let result = report_at(
            &state,
            ReportRequest {
                range: ReportRangeView::Period {
                    period: crate::dto::PeriodView::Day,
                    date: None,
                },
                style: None,
            },
            now(),
        );
        assert_eq!(result.unwrap_err().message.code, Code::ReadLog);
        assert!(!state.has_log_cache());
    }

    #[test]
    fn export_does_not_replace_an_existing_file_or_log_alias() {
        let dir = TempDir::new().unwrap();
        let log = dir.path().join("timelog.txt");
        let report = dir.path().join("report.txt");
        let hardlink = dir.path().join("hardlink.txt");
        let folder = dir.path().join("sub");
        fs::create_dir(&folder).unwrap();
        fs::write(&log, b"original log\r\n").unwrap();
        fs::write(&report, b"original report").unwrap();
        fs::hard_link(&log, &hardlink).unwrap();
        let state = state(dir.path(), log.clone());
        for path in [folder.join("../timelog.txt"), report.clone(), hardlink] {
            assert!(export_report(&state, Some(path), "New report\n").is_err());
        }
        #[cfg(unix)]
        {
            let alias = dir.path().join("symlink.txt");
            std::os::unix::fs::symlink(&log, &alias).unwrap();
            assert!(export_report(&state, Some(alias), "New report\n").is_err());
        }
        assert_eq!(fs::read(&log).unwrap(), b"original log\r\n");
        assert_eq!(fs::read(&report).unwrap(), b"original report");
    }

    #[test]
    fn export_rejects_the_uncreated_log_and_its_dangling_symlink_target() {
        let dir = TempDir::new().unwrap();
        let absent = dir.path().join("timelog.txt");
        let app = state(dir.path(), absent.clone());
        assert!(export_report(&app, Some(absent.clone()), "Report\n").is_err());
        #[cfg(unix)]
        {
            let alias = dir.path().join("timelog-link.txt");
            let middle = dir.path().join("middle.txt");
            std::os::unix::fs::symlink("middle.txt", &alias).unwrap();
            std::os::unix::fs::symlink("timelog.txt", &middle).unwrap();
            let app = state(dir.path(), alias.clone());
            for path in [alias.clone(), middle.clone(), absent.clone()] {
                assert!(export_report(&app, Some(path), "Report\n").is_err());
            }
            assert!(fs::symlink_metadata(alias).unwrap().is_symlink());
            assert!(fs::symlink_metadata(middle).unwrap().is_symlink());
        }
        assert!(!absent.exists());
    }

    #[test]
    fn equivalent_file_names_are_reserved_for_the_uncreated_log() {
        let dir = TempDir::new().unwrap();
        for (log_name, equivalent) in [
            ("timelog.txt", "TIMELOG.TXT"),
            ("Café σ.txt", "Cafe\u{301} ς.txt"),
        ] {
            let log_path = dir.path().join(log_name);
            let app = state(dir.path(), log_path.clone());
            let alternate = dir.path().join(equivalent);
            assert!(export_report(&app, Some(alternate.clone()), "Report\n").is_err());
            assert!(!log_path.exists());
            assert!(!alternate.exists());
        }
    }

    #[test]
    fn only_a_selected_free_path_receives_the_preview_bytes() {
        let dir = TempDir::new().unwrap();
        let state = state(dir.path(), dir.path().join("timelog.txt"));
        assert!(!export_report(&state, None, "Report\n").unwrap());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        let path = dir.path().join("report.txt");
        let text = "Report\nRévision – 1:15\n";
        assert!(export_report(&state, Some(path.clone()), text).unwrap());
        assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
    }
}
