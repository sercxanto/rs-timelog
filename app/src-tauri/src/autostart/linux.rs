//! XDG login registration. The plugin's Linux backend assumes ~/.config,
//! tests for file existence, and writes the executable path unquoted.
use super::Backend;
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
};
use tauri::Manager;

pub(crate) struct Native(pub tauri::AppHandle);

impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        read_status(&entry_path()?)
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
            match fs::remove_file(entry) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(error),
            }
        }
    }
}

fn entry_path() -> io::Result<PathBuf> {
    dirs::config_dir()
        .map(|path| path.join("autostart/rs-timelog.desktop"))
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

fn read_status(entry: &Path) -> io::Result<bool> {
    match fs::read_to_string(entry) {
        Ok(data) => desktop_entry_enabled(&data),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn desktop_entry_enabled(data: &str) -> io::Result<bool> {
    let mut group = false;
    let mut disabled = false;
    let mut application = false;
    let mut command = false;
    for line in data.lines().map(str::trim) {
        if line.starts_with('[') {
            group = line == "[Desktop Entry]";
        } else if group && let Some((key, value)) = line.split_once('=') {
            let value = value.trim();
            match key.trim() {
                "Hidden" if value == "true" => disabled = true,
                "X-GNOME-Autostart-enabled" if value == "false" => disabled = true,
                "Type" => application = value == "Application",
                "Exec" => command = !value.is_empty(),
                _ => {}
            }
        }
    }
    if disabled {
        Ok(false)
    } else if application && command {
        Ok(true)
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid login startup desktop entry",
        ))
    }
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
    let dir = entry
        .parent()
        .expect("desktop entry has a parent directory");
    fs::create_dir_all(dir)?;
    let mut output = tempfile::NamedTempFile::new_in(dir)?;
    write!(
        output,
        "[Desktop Entry]\nType=Application\nName=rs-timelog\nExec={command}\nTerminal=false\n"
    )?;
    output.persist(entry)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_the_durable_appimage_and_quotes_the_startup_command() {
        let home = tempfile::tempdir().unwrap();
        let target = home.path().join("rs timelog % stable.AppImage");
        fs::write(&target, b"synthetic appimage").unwrap();
        let mount = Path::new("/tmp/.mount_rs123");
        let executable = mount.join("usr/bin/rs-timelog");
        assert!(startup_target(&executable, None, Some(mount)).is_err());
        let entry = home.path().join("config/autostart/rs-timelog.desktop");
        assert!(!read_status(&entry).unwrap());
        register(
            &entry,
            startup_target(&executable, Some(&target), Some(mount)).unwrap(),
        )
        .unwrap();
        assert!(read_status(&entry).unwrap());
        let desktop = fs::read_to_string(&entry).unwrap();
        assert!(desktop.contains(&format!(
            "\nExec=\"{}/rs timelog %% stable.AppImage\"\n",
            home.path().display()
        )));
        assert!(!desktop.contains(".mount_"));
    }

    #[test]
    fn reads_disabled_and_invalid_desktop_entries() {
        let base = "[Desktop Entry]\nType=Application\nExec=/usr/bin/rs-timelog\n";
        assert!(desktop_entry_enabled(base).unwrap());
        assert!(!desktop_entry_enabled(&format!("{base}Hidden=true\n")).unwrap());
        assert!(
            !desktop_entry_enabled(&format!("{base}X-GNOME-Autostart-enabled=false\n")).unwrap()
        );
        assert!(desktop_entry_enabled("[Desktop Entry]\nType=Application\n").is_err());
    }
}
