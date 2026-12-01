//! Register a quoted command under the current user's Run key. The plugin
//! checks the Windows startup approval state, but writes an unquoted command.
use super::Backend;
use std::io;
use tauri_plugin_autostart::ManagerExt;
use windows_registry::{CURRENT_USER, Type};

const NAME: &str = "rs-timelog";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const APPROVAL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

pub(crate) struct Native(pub tauri::AppHandle);

impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        self.0.autolaunch().is_enabled().map_err(io::Error::other)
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
            let result = CURRENT_USER
                .options()
                .write()
                .open(RUN)
                .and_then(|key| key.remove_value(NAME));
            match result.map_err(io::Error::from) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            }
        }
    }
}
