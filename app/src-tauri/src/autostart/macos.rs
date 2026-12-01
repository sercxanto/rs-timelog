//! Manage the application's user Launch Agent without changing launchd's
//! separately persisted user or administrator disable override.
use super::{Backend, Restore, launch_agent, registration_file};
use nix::{
    errno::Errno,
    unistd::{AccessFlags, access, getuid},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) struct Native(String);

impl Native {
    pub(crate) fn new(app: &tauri::AppHandle) -> Self {
        Self(app.config().identifier.clone())
    }
}

impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        let agent = match fs::read(agent_path()?) {
            Ok(agent) => agent,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        let Some((program, disabled)) = launch_agent::registration(&agent)? else {
            return Ok(false);
        };
        if disable_override()?.unwrap_or(disabled) {
            return Ok(false);
        }
        let program = Path::new(&program);
        match access(program, AccessFlags::X_OK) {
            Ok(()) => fs::metadata(program).map(|metadata| metadata.is_file()),
            Err(Errno::ENOENT | Errno::ENOTDIR | Errno::EACCES) => Ok(false),
            Err(error) => Err(io::Error::from_raw_os_error(error as i32)),
        }
    }

    fn capture(&self) -> io::Result<Restore<'_>> {
        let path = agent_path()?;
        let previous = registration_file::Snapshot::read(&path)?;
        Ok(Box::new(move || previous.restore(&path)))
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        let path = agent_path()?;
        if !enabled {
            return registration_file::remove(&path);
        }
        if disable_override()? == Some(true) {
            return Err(io::Error::other(
                "macOS has disabled this launch agent. Allow rs-timelog in Login Items before retrying.",
            ));
        }
        let program = std::env::current_exe()?.canonicalize()?;
        let program = program
            .to_str()
            .ok_or_else(|| io::Error::other("Launch agent executable path is not Unicode"))?;
        let data = launch_agent::serialize(program, &self.0)?;
        registration_file::write(&path, &data, 0o600)
    }
}

fn agent_path() -> io::Result<PathBuf> {
    let home = dirs::home_dir().ok_or_else(|| io::Error::other("Home directory is unavailable"))?;
    Ok(home
        .join("Library/LaunchAgents")
        .join(format!("{}.plist", launch_agent::LABEL)))
}

fn disable_override() -> io::Result<Option<bool>> {
    let domain = format!("gui/{}", getuid());
    let output = Command::new("/bin/launchctl")
        .args(["print-disabled", &domain])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other(
            "Could not read the user's launchd disable status",
        ));
    }
    let text = std::str::from_utf8(&output.stdout).map_err(io::Error::other)?;
    launch_agent::disabled_override(text)
}
