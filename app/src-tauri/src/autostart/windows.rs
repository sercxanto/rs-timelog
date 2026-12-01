//! Read and update the app's Run and StartupApproved values for the same user.
use super::{Backend, Restore, windows_approval};
use std::io;
use windows_registry::{CURRENT_USER, Type, Value};

const NAME: &str = "rs-timelog";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const APPROVAL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

pub(crate) struct Native;

impl Native {
    pub(crate) fn new(_: &tauri::AppHandle) -> Self {
        Self
    }
}

impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        let Some(command) = value(RUN)? else {
            return Ok(false);
        };
        let valid_type = matches!(command.ty(), Type::String | Type::ExpandString);
        let valid_text = String::from_utf16(command.as_wide())
            .is_ok_and(|text| !text.trim_end_matches('\0').trim().is_empty());
        if !valid_type || !valid_text {
            return Err(io::Error::other(
                "The current user's Run command is invalid",
            ));
        }
        let approval = value(APPROVAL)?;
        if approval
            .as_ref()
            .is_some_and(|value| value.ty() != Type::Bytes)
        {
            return Err(io::Error::other(
                "The current user's startup approval has an unsupported registry type",
            ));
        }
        windows_approval::enabled(approval.as_deref())
    }

    fn capture(&self) -> io::Result<Restore<'_>> {
        let run = value(RUN)?;
        let approval = value(APPROVAL)?;
        Ok(Box::new(move || {
            let run = restore_value(RUN, run.as_ref());
            let approval = restore_value(APPROVAL, approval.as_ref());
            run.and(approval)
        }))
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        if enabled {
            let executable = std::env::current_exe()?;
            let path = executable.to_str().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Executable path is not Unicode",
                )
            })?;
            CURRENT_USER
                .create(RUN)?
                .set_string(NAME, format!("\"{path}\""))?;
            // Task Manager retains a previous rejection after the Run value is removed.
            // This branch only runs on an explicit request to enable startup.
            match CURRENT_USER
                .options()
                .write()
                .open(APPROVAL)
                .map_err(io::Error::from)
            {
                Ok(key) => {
                    let mut approval = [0; 12];
                    approval[0] = 2;
                    key.set_bytes(NAME, Type::Bytes, &approval)?;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            Ok(())
        } else {
            remove_value(RUN)
        }
    }
}

fn value(path: &str) -> io::Result<Option<Value>> {
    match CURRENT_USER
        .open(path)
        .and_then(|key| key.get_value(NAME))
        .map_err(io::Error::from)
    {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn remove_value(path: &str) -> io::Result<()> {
    let result = CURRENT_USER
        .options()
        .write()
        .open(path)
        .and_then(|key| key.remove_value(NAME));
    match result.map_err(io::Error::from) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn restore_value(path: &str, previous: Option<&Value>) -> io::Result<()> {
    if matches!(value(path), Ok(actual) if actual.as_ref() == previous) {
        return Ok(());
    }
    match previous {
        Some(value) => CURRENT_USER.create(path)?.set_value(NAME, value)?,
        None => remove_value(path)?,
    }
    if value(path)?.as_ref() == previous {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "Login registration could not be restored in {path}"
        )))
    }
}
