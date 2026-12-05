//! Start the Linux packages with a compatible WebKit renderer.

use std::{env, ffi::OsStr, io, os::unix::process::CommandExt, process::Command};

use tauri::utils::{config::BundleType, platform::bundle_type};

const DISABLE_COMPOSITING: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";
const FORCE_COMPOSITING: &str = "WEBKIT_FORCE_COMPOSITING_MODE";
const ADDED_DEFAULT: &str = "RS_TIMELOG_WEBKIT_COMPOSITING_DEFAULT";
const OPEN_HOST_LOG: &str = "--open-host-log";

fn uses_compatible_renderer() -> bool {
    matches!(bundle_type(), Some(BundleType::Deb | BundleType::AppImage))
}

/// Run before initializing WebKit. Re-exec with the new environment so no
/// library threads can race a mutation of the current process's environment.
pub(crate) fn prepare() -> io::Result<()> {
    if !uses_compatible_renderer() {
        return Ok(());
    }
    run_host_opener();
    if env::var_os(DISABLE_COMPOSITING).is_some() || env::var_os(FORCE_COMPOSITING).is_some() {
        return Ok(());
    }
    let executable = env::current_exe()?;
    let mut args = env::args_os();
    let mut command = Command::new(executable);
    if let Some(argv_zero) = args.next() {
        command.arg0(argv_zero);
    }
    Err(command
        .args(args)
        .env(DISABLE_COMPOSITING, "1")
        .env(ADDED_DEFAULT, "1")
        .exec())
}

/// The editor must receive the caller's environment without the rendering
/// default we added. The helper uses the ordinary system opener in that
/// environment, including its desktop-specific fallback commands.
pub(crate) fn open_host_log(path: &str) -> Option<Result<(), String>> {
    if !uses_compatible_renderer() || env::var_os(ADDED_DEFAULT).as_deref() != Some(OsStr::new("1"))
    {
        return None;
    }
    Some((|| {
        let output = Command::new(env::current_exe().map_err(|error| error.to_string())?)
            .args([OPEN_HOST_LOG, path])
            .env_remove(ADDED_DEFAULT)
            .env_remove(DISABLE_COMPOSITING)
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            let error = String::from_utf8_lossy(&output.stderr);
            if error.trim().is_empty() {
                Err(format!(
                    "The host editor launcher exited with {}",
                    output.status
                ))
            } else {
                Err(error.trim().to_owned())
            }
        }
    })())
}

/// Handle the internal editor invocation before any desktop initialization.
fn run_host_opener() {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(OPEN_HOST_LOG)) {
        return;
    }
    let result = match (args.next(), args.next()) {
        (Some(path), None) => {
            tauri_plugin_opener::open_path(path, None::<&str>).map_err(|error| error.to_string())
        }
        _ => Err("The host editor launcher needs one path".to_owned()),
    };
    match result {
        Ok(()) => std::process::exit(0),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
