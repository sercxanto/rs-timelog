//! Manage the application's user Launch Agent without changing launchd's
//! separately persisted user or administrator disable override.
use super::{Backend, Restore, launch_agent, registration_file};
use nix::{
    errno::Errno,
    unistd::{AccessFlags, access, getuid},
};
use std::{
    env, fmt, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug)]
pub(super) struct TemporaryTarget;

impl fmt::Display for TemporaryTarget {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Move rs-timelog to Applications or another permanent location and reopen it before enabling login startup.")
    }
}

impl std::error::Error for TemporaryTarget {}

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
            Ok(()) => {
                let program = program.canonicalize()?;
                Ok(program.is_file() && is_durable(&program)?)
            }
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
        let program = env::current_exe()?.canonicalize()?;
        if !is_durable(&program)? {
            return Err(io::Error::other(TemporaryTarget));
        }
        if disable_override()? == Some(true) {
            return Err(io::Error::other(
                "macOS has disabled this launch agent. Allow rs-timelog in Login Items before retrying.",
            ));
        }
        let program = program
            .to_str()
            .ok_or_else(|| io::Error::other("Launch agent executable path is not Unicode"))?;
        let data = launch_agent::serialize(program, &self.0)?;
        registration_file::write(&path, &data, 0o600)
    }
}

fn is_durable(program: &Path) -> io::Result<bool> {
    let temp = env::temp_dir();
    let temp = temp.canonicalize().unwrap_or(temp);
    if program.starts_with(temp) || !launch_agent::durable_location(program, &[]) {
        return Ok(false);
    }
    let mounts = disk_image_mounts()?;
    Ok(launch_agent::durable_location(program, &mounts))
}

fn disk_image_mounts() -> io::Result<Vec<PathBuf>> {
    let output = Command::new("/usr/bin/hdiutil")
        .args(["info", "-plist"])
        .output()?;
    if !output.status.success() {
        return Err(io::Error::other("Could not verify the mounted disk images"));
    }
    let mounts = launch_agent::image_mount_points(&output.stdout)?;
    Ok(mounts
        .into_iter()
        .map(|mount| mount.canonicalize().unwrap_or(mount))
        .collect())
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

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_native_disk_image_inventory() {
        super::disk_image_mounts().unwrap();
    }
}
