//! XDG login registration. The plugin's Linux backend assumes ~/.config,
//! tests for file existence, and writes the executable path unquoted.
use super::{Backend, Restore, registration_file};
use nix::{
    errno::Errno,
    unistd::{AccessFlags, access},
};
use std::{
    env,
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};
use tauri::Manager;

const ENTRY: &str = "autostart/rs-timelog.desktop";
const DISABLED_OVERRIDE: &[u8] =
    b"[Desktop Entry]\nType=Application\nName=rs-timelog\nHidden=true\n";

pub(crate) struct Native(tauri::AppHandle);

impl Native {
    pub(crate) fn new(app: &tauri::AppHandle) -> Self {
        Self(app.clone())
    }
}

impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        let environments = env::var("XDG_CURRENT_DESKTOP").ok();
        let path = env::var_os("PATH");
        status(
            &entry_path()?,
            &system_dirs(),
            environments.as_deref(),
            path.as_deref(),
        )
    }

    fn capture(&self) -> io::Result<Restore<'_>> {
        let path = entry_path()?;
        let previous = registration_file::Snapshot::read(&path)?;
        Ok(Box::new(move || previous.restore(&path)))
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        let entry = entry_path()?;
        if enabled {
            let env = self.0.env();
            let executable = std::env::current_exe()?;
            let target = startup_target(
                &executable,
                env.appimage.as_deref().map(Path::new),
                env.appdir.as_deref().map(Path::new),
            )?;
            register(&entry, target)
        } else {
            disable(&entry, &system_dirs())
        }
    }
}

fn entry_path() -> io::Result<PathBuf> {
    dirs::config_dir()
        .map(|path| path.join(ENTRY))
        .ok_or_else(|| io::Error::other("XDG configuration directory is unavailable"))
}

fn system_dirs() -> Vec<PathBuf> {
    let configured = env::var_os("XDG_CONFIG_DIRS").filter(|value| !value.is_empty());
    configured.map_or_else(
        || vec![PathBuf::from("/etc/xdg")],
        |dirs| {
            env::split_paths(&dirs)
                .filter(|path| path.is_absolute())
                .collect()
        },
    )
}

fn disable(entry: &Path, system_dirs: &[PathBuf]) -> io::Result<()> {
    // An explicit disable must succeed even if a lower-priority source
    // is unreadable. The user mask hides that source without opening it.
    let may_have_system_entry = system_dirs.iter().any(|directory| {
        !matches!(fs::symlink_metadata(directory.join(ENTRY)), Err(error)
            if error.kind() == io::ErrorKind::NotFound)
    });
    if may_have_system_entry {
        registration_file::write(entry, DISABLED_OVERRIDE, 0o600)
    } else {
        registration_file::remove(entry)
    }
}

fn startup_target<'a>(
    executable: &'a Path,
    appimage: Option<&'a Path>,
    appdir: Option<&Path>,
) -> io::Result<&'a Path> {
    let is_mount = |path: &Path| {
        path.components()
            .any(|part| part.as_os_str().to_string_lossy().starts_with(".mount_"))
    };
    let in_appimage = is_mount(executable) || appdir.is_some_and(|dir| executable.starts_with(dir));
    let target = if in_appimage {
        appimage.unwrap_or(executable)
    } else {
        executable
    };
    if !target.is_absolute()
        || appdir.is_some_and(|dir| target.starts_with(dir))
        || is_mount(target)
    {
        return Err(io::Error::other(
            "A permanent executable or AppImage path is required",
        ));
    }
    Ok(target)
}

fn read_desktop_entry(entry: &Path) -> io::Result<Option<String>> {
    match fs::metadata(entry) {
        Ok(metadata) if metadata.is_file() => fs::read_to_string(entry).map(Some),
        Ok(_) => Err(io::Error::other(
            "Login startup desktop entry is not a regular file",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn system_desktop_entry(system_dirs: &[PathBuf]) -> io::Result<Option<String>> {
    for directory in system_dirs {
        if let Some(data) = read_desktop_entry(&directory.join(ENTRY))? {
            return Ok(Some(data));
        }
    }
    Ok(None)
}

fn status(
    entry: &Path,
    system_dirs: &[PathBuf],
    desktops: Option<&str>,
    path: Option<&OsStr>,
) -> io::Result<bool> {
    match read_desktop_entry(entry)? {
        Some(data) => desktop_entry_enabled(&data, desktops, path),
        None => match system_desktop_entry(system_dirs)? {
            Some(data) => desktop_entry_enabled(&data, desktops, path),
            None => Ok(false),
        },
    }
}

fn invalid_entry(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn desktop_entry_enabled(
    data: &str,
    desktops: Option<&str>,
    path: Option<&OsStr>,
) -> io::Result<bool> {
    let mut group = false;
    let mut disabled = false;
    let mut gnome_disabled = false;
    let mut application = false;
    let mut command = false;
    let mut only = None;
    let mut never = None;
    let mut try_exec = None;
    for line in data.lines().map(str::trim) {
        if line.starts_with('[') {
            group = line == "[Desktop Entry]";
        } else if group && let Some((key, value)) = line.split_once('=') {
            let value = value.trim();
            match key.trim() {
                "Hidden" if value == "true" => disabled = true,
                "X-GNOME-Autostart-enabled" if value == "false" => gnome_disabled = true,
                "Type" => application = value == "Application",
                "Exec" => command = !value.is_empty(),
                "OnlyShowIn" => only = Some(value),
                "NotShowIn" => never = Some(value),
                "TryExec" if !value.is_empty() => try_exec = Some(value),
                _ => {}
            }
        }
    }
    if disabled {
        return Ok(false);
    }
    if !application || !command || (only.is_some() && never.is_some()) {
        return Err(invalid_entry("Invalid login startup desktop entry"));
    }
    if let Some(list) = only.or(never) {
        let desktops = desktops
            .filter(|value| !value.is_empty())
            .ok_or_else(|| io::Error::other("Current desktop environment is unavailable"))?;
        if list.contains('\\') {
            return Err(invalid_entry(
                "Cannot verify the login startup desktop restriction",
            ));
        }
        let matches = desktops.split(':').any(|desktop| {
            !desktop.is_empty() && list.split(';').any(|allowed| allowed == desktop)
        });
        if matches != only.is_some() {
            return Ok(false);
        }
    }
    if let Some(executable) = try_exec
        && !try_exec_available(executable, path)?
    {
        return Ok(false);
    }
    // The GNOME hint is not part of the XDG standard and systemd's
    // generator does not honor it. A GNOME session may use either launcher.
    if gnome_disabled
        && desktops.is_none_or(|value| {
            value.is_empty() || value.split(':').any(|desktop| desktop == "GNOME")
        })
    {
        return Err(io::Error::other(
            "Cannot verify whether the desktop honors the GNOME autostart setting",
        ));
    }
    Ok(true)
}

fn try_exec_available(executable: &str, path: Option<&OsStr>) -> io::Result<bool> {
    if executable.contains('\\') {
        return Err(invalid_entry("Cannot verify the escaped TryExec path"));
    }
    let program = Path::new(executable);
    let is_executable = |path: &Path| match access(path, AccessFlags::X_OK) {
        Ok(()) => fs::metadata(path).map(|metadata| metadata.is_file()),
        Err(Errno::ENOENT | Errno::ENOTDIR | Errno::EACCES) => Ok(false),
        Err(error) => Err(io::Error::from_raw_os_error(error as i32)),
    };
    if program.is_absolute() {
        return is_executable(program);
    }
    if executable.contains('/') {
        return Err(invalid_entry(
            "TryExec requires an absolute path or a program name",
        ));
    }
    let path = path.ok_or_else(|| io::Error::other("PATH for verifying TryExec is unavailable"))?;
    for directory in env::split_paths(path) {
        if !directory.is_absolute() {
            return Err(io::Error::other(
                "Cannot verify a relative PATH entry for TryExec",
            ));
        }
        if is_executable(&directory.join(program))? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn desktop_exec(target: &Path) -> io::Result<String> {
    let path = target
        .to_str()
        .filter(|path| !path.chars().any(char::is_control))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Executable path cannot be represented in a desktop entry",
            )
        })?;
    let mut quoted = String::from("\"");
    for ch in path.chars() {
        // Exec unescapes the key-file value first and then the quoted argument.
        match ch {
            '\\' => quoted.push_str(r"\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str(r"\\");
                quoted.push(ch);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    Ok(quoted)
}

fn register(entry: &Path, target: &Path) -> io::Result<()> {
    let command = desktop_exec(target)?;
    if !target.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Login startup target is not a file",
        ));
    }
    let data = format!(
        "[Desktop Entry]\nType=Application\nName=rs-timelog\nExec={command}\nTerminal=false\n"
    );
    registration_file::write(entry, data.as_bytes(), 0o600)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn uses_the_durable_appimage_and_quotes_the_startup_command() {
        let home = tempfile::tempdir().unwrap();
        let target = home.path().join("rs timelog % stable.AppImage");
        fs::write(&target, b"synthetic appimage").unwrap();
        let mount = Path::new("/tmp/.mount_rs123");
        let executable = mount.join("usr/bin/rs-timelog");
        assert!(startup_target(&executable, None, Some(mount)).is_err());
        let entry = home.path().join("config/autostart/rs-timelog.desktop");
        assert!(!status(&entry, &[], None, None).unwrap());
        register(
            &entry,
            startup_target(&executable, Some(&target), Some(mount)).unwrap(),
        )
        .unwrap();
        assert!(status(&entry, &[], None, None).unwrap());
        let desktop = fs::read_to_string(&entry).unwrap();
        assert!(desktop.contains(&format!(
            "\nExec=\"{}/rs timelog %% stable.AppImage\"\n",
            home.path().display()
        )));
        assert!(!desktop.contains(".mount_"));
    }

    #[test]
    fn evaluates_desktop_and_executable_restrictions() {
        let base = "[Desktop Entry]\nType=Application\nExec=/usr/bin/rs-timelog\n";
        let only = format!("{base}OnlyShowIn=GNOME;XFCE;\n");
        let never = format!("{base}NotShowIn=GNOME;XFCE;\n");
        assert!(desktop_entry_enabled(&only, Some("ubuntu:GNOME"), None).unwrap());
        assert!(!desktop_entry_enabled(&only, Some("KDE"), None).unwrap());
        assert!(desktop_entry_enabled(&only, None, None).is_err());
        assert!(!desktop_entry_enabled(&never, Some("XFCE"), None).unwrap());
        assert!(desktop_entry_enabled(&never, Some("KDE"), None).unwrap());

        let installed = tempfile::tempdir().unwrap();
        let path = Some(installed.path().as_os_str());
        let executable = installed.path().join("synthetic-executable");
        let via_path = format!("{base}TryExec=synthetic-executable\n");
        let absolute = format!("{base}TryExec={}\n", executable.display());
        assert!(!desktop_entry_enabled(&via_path, None, path).unwrap());
        fs::write(&executable, b"synthetic command").unwrap();
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(!desktop_entry_enabled(&absolute, None, None).unwrap());
        fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(desktop_entry_enabled(&absolute, None, None).unwrap());
        assert!(desktop_entry_enabled(&via_path, None, path).unwrap());
        assert!(desktop_entry_enabled(&via_path, None, None).is_err());
    }

    #[test]
    fn disabling_a_systemwide_registration_masks_it_in_the_user_directory() {
        let home = tempfile::tempdir().unwrap();
        let user = home.path().join("user").join(ENTRY);
        let system = [home.path().join("first"), home.path().join("second")];
        let first = system[0].join(ENTRY);
        let second = system[1].join(ENTRY);
        let active = b"[Desktop Entry]\nType=Application\nExec=/usr/bin/rs-timelog\n";
        registration_file::write(&second, active, 0o600).unwrap();
        assert!(status(&user, &system, None, None).unwrap());
        registration_file::write(&first, DISABLED_OVERRIDE, 0o600).unwrap();
        assert!(!status(&user, &system, None, None).unwrap());
        registration_file::remove(&first).unwrap();
        disable(&user, &system).unwrap();
        assert!(!status(&user, &system, None, None).unwrap());
        assert_eq!(fs::read(&user).unwrap(), DISABLED_OVERRIDE);
        assert_eq!(fs::read(&second).unwrap(), active);
    }

    #[test]
    fn a_valid_user_entry_can_be_disabled_over_a_malformed_system_entry() {
        let home = tempfile::tempdir().unwrap();
        let user = home.path().join("user").join(ENTRY);
        let systems = [home.path().join("system")];
        let system = systems[0].join(ENTRY);
        let malformed = [0xff];
        registration_file::write(&system, &malformed, 0o600).unwrap();
        registration_file::write(
            &user,
            b"[Desktop Entry]\nType=Application\nExec=/usr/bin/rs-timelog\n",
            0o600,
        )
        .unwrap();
        assert!(status(&user, &systems, None, None).unwrap());
        disable(&user, &systems).unwrap();
        assert!(!status(&user, &systems, None, None).unwrap());
        assert_eq!(fs::read(&system).unwrap(), malformed);
    }

    #[test]
    fn a_gnome_disable_hint_does_not_disable_other_desktops() {
        let data = "[Desktop Entry]\nType=Application\nExec=/usr/bin/rs-timelog\nX-GNOME-Autostart-enabled=false\n";
        assert!(desktop_entry_enabled(data, Some("KDE"), None).unwrap());
        assert!(desktop_entry_enabled(data, Some("GNOME"), None).is_err());
        assert!(desktop_entry_enabled(data, None, None).is_err());
    }

    #[test]
    fn rollback_restores_disabled_entry_content_and_mode_or_symlink() {
        let home = tempfile::tempdir().unwrap();
        let user = home.path().join(ENTRY);
        let old = b"[Desktop Entry]\nHidden=true\n# Keep this exact user state.\n";
        let executable = home.path().join("executable");
        fs::write(&executable, b"synthetic command").unwrap();
        registration_file::write(&user, old, 0o640).unwrap();
        let saved = registration_file::Snapshot::read(&user).unwrap();
        register(&user, &executable).unwrap();
        assert!(status(&user, &[], None, None).unwrap());
        saved.restore(&user).unwrap();
        assert_eq!(fs::read(&user).unwrap(), old);
        assert_eq!(
            fs::metadata(&user).unwrap().permissions().mode() & 0o777,
            0o640
        );
        assert!(!status(&user, &[], None, None).unwrap());

        let target = home.path().join("disabled.desktop");
        fs::rename(&user, &target).unwrap();
        std::os::unix::fs::symlink(&target, &user).unwrap();
        let saved = registration_file::Snapshot::read(&user).unwrap();
        register(&user, &executable).unwrap();
        saved.restore(&user).unwrap();
        assert_eq!(fs::read_link(&user).unwrap(), target);
        assert_eq!(fs::read(target).unwrap(), old);
    }

    #[test]
    fn reads_disabled_and_invalid_desktop_entries() {
        let base = "[Desktop Entry]\nType=Application\nExec=/usr/bin/rs-timelog\n";
        assert!(desktop_entry_enabled(base, None, None).unwrap());
        assert!(!desktop_entry_enabled(&format!("{base}Hidden=true\n"), None, None).unwrap());
        assert!(desktop_entry_enabled("[Desktop Entry]\nType=Application\n", None, None).is_err());
    }
}
