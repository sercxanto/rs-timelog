//! The personal XDG login entry.
use super::{Backend, registration_file};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};
use tauri::Manager;

const ENTRY: &str = "autostart/rs-timelog.desktop";
pub(crate) struct Native(tauri::AppHandle);

impl Native {
    pub(crate) fn new(app: &tauri::AppHandle) -> Self {
        Self(app.clone())
    }
}

impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        status(&entry_path()?)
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
            registration_file::remove(&entry)
        }
    }
}

fn entry_path() -> io::Result<PathBuf> {
    dirs::config_dir()
        .map(|path| path.join(ENTRY))
        .ok_or_else(|| io::Error::other("XDG configuration directory is unavailable"))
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

fn status(entry: &Path) -> io::Result<bool> {
    let Some(data) = registration_file::read(entry)? else {
        return Ok(false);
    };
    desktop_entry_enabled(
        std::str::from_utf8(&data)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
    )
}

fn desktop_entry_enabled(data: &str) -> io::Result<bool> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid login startup desktop entry",
        )
    };
    let mut fields = HashMap::new();
    let mut in_entry = false;
    let mut found = false;
    for line in data.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            if in_entry && found {
                return Err(invalid());
            }
            found |= in_entry;
        } else if in_entry && !line.is_empty() && !line.starts_with('#') {
            let (key, value) = line.split_once('=').ok_or_else(invalid)?;
            if fields.insert(key.trim(), value.trim()).is_some() {
                return Err(invalid());
            }
        }
    }
    let flag = |key| match fields.get(key) {
        Some(&"true") => Ok(Some(true)),
        Some(&"false") => Ok(Some(false)),
        None => Ok(None),
        _ => Err(invalid()),
    };
    let hidden = flag("Hidden")?;
    let gnome_enabled = flag("X-GNOME-Autostart-enabled")?;
    if hidden == Some(true) || gnome_enabled == Some(false) {
        return Ok(false);
    }
    if fields.get("Type") != Some(&"Application")
        || fields.get("Exec").is_none_or(|value| value.is_empty())
    {
        return Err(invalid());
    }
    Ok(true)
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
    registration_file::write(entry, data.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn uses_the_durable_appimage_and_quotes_the_startup_command() {
        let home = tempfile::tempdir().unwrap();
        let target = home.path().join("rs timelog % stable.AppImage");
        fs::write(&target, b"synthetic appimage").unwrap();
        let mount = Path::new("/tmp/.mount_rs123");
        let executable = mount.join("usr/bin/rs-timelog");
        assert!(startup_target(&executable, None, Some(mount)).is_err());
        let entry = home.path().join("config/autostart/rs-timelog.desktop");
        assert!(!status(&entry).unwrap());
        register(
            &entry,
            startup_target(&executable, Some(&target), Some(mount)).unwrap(),
        )
        .unwrap();
        assert!(status(&entry).unwrap());
        assert_eq!(
            fs::metadata(&entry).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let desktop = fs::read_to_string(&entry).unwrap();
        assert!(desktop.contains(&format!(
            "\nExec=\"{}/rs timelog %% stable.AppImage\"\n",
            home.path().display()
        )));
        assert!(!desktop.contains(".mount_"));
    }

    #[test]
    fn personal_only() {
        let home = tempfile::tempdir().unwrap();
        let entry = home.path().join("personal").join(ENTRY);
        let system = home.path().join("system").join(ENTRY);
        let original = b"[Desktop Entry]\nType=Application\nExec=/app\n";
        registration_file::write(&system, original).unwrap();
        assert!(!status(&entry).unwrap());
        register(&entry, &std::env::current_exe().unwrap()).unwrap();
        assert!(status(&entry).unwrap());
        registration_file::remove(&entry).unwrap();
        registration_file::remove(&entry).unwrap();
        assert!(!status(&entry).unwrap());
        assert!(!entry.exists());
        assert_eq!(fs::read(&system).unwrap(), original);
    }

    #[test]
    fn personal_status() {
        let base = "[Desktop Entry]\nType=Application\nExec=/app\n";
        assert!(
            desktop_entry_enabled(&format!(
                "{base}OnlyShowIn=X;\nNotShowIn=Y;\nTryExec=/absent"
            ))
            .unwrap()
        );
        assert!(!desktop_entry_enabled("[Desktop Entry]\nHidden=true").unwrap());
        assert!(!desktop_entry_enabled(&format!("{base}X-GNOME-Autostart-enabled=false")).unwrap());
        assert!(desktop_entry_enabled("[Other]\nHidden=true\nExec=/app").is_err());
        assert!(desktop_entry_enabled("[Desktop Entry]\nType=Application\nExec=").is_err());
        assert!(desktop_entry_enabled("[Desktop Entry]\nExec=/app").is_err());
        assert!(desktop_entry_enabled(&format!("{base}Hidden=invalid")).is_err());
        assert!(desktop_entry_enabled(&format!("{base}[Other]\nHidden=true")).unwrap());
    }

    #[test]
    fn malformed_personal_entry_is_unknown_even_after_a_disable_marker() {
        let home = tempfile::tempdir().unwrap();
        let entry = home.path().join("rs-timelog.desktop");
        for data in [
            "[Desktop Entry]\nHidden=true\nX-GNOME-Autostart-enabled=invalid",
            "[Desktop Entry]\nX-GNOME-Autostart-enabled=invalid\nHidden=true",
            "[Desktop Entry]\nType=Application\n[Desktop Entry]\nExec=/app",
            "[Desktop Entry]\nHidden=true\nHidden=false",
        ] {
            fs::write(&entry, data).unwrap();
            assert!(status(&entry).is_err(), "{data}");
        }
    }

    #[test]
    fn unreadable_entry_is_not_absent() {
        let home = tempfile::tempdir().unwrap();
        assert!(status(home.path()).is_err());
        let entry = home.path().join("bad.desktop");
        fs::write(&entry, [0xff]).unwrap();
        assert!(status(&entry).is_err());
        let link = home.path().join("link.desktop");
        std::os::unix::fs::symlink("missing", &link).unwrap();
        assert!(status(&link).is_err());
    }
}
