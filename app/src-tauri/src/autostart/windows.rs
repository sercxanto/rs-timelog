//! Manage the current user's Run value. Task Manager owns startup approval.
use super::{Backend, registry_entry_missing, windows_approval};
use std::io;
use windows_registry::{CURRENT_USER, Type, Value};

const NAME: &str = "rs-timelog";
const RUN: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run";
const APPROVAL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

#[derive(Debug)]
pub(super) struct ApprovalBlocked;

impl std::fmt::Display for ApprovalBlocked {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str("Task Manager has disabled login startup")
    }
}

impl std::error::Error for ApprovalBlocked {}

pub(crate) struct Native {
    run: String,
    approval: String,
}

impl Native {
    pub(crate) fn new(_: &tauri::AppHandle) -> Self {
        Self {
            run: RUN.into(),
            approval: APPROVAL.into(),
        }
    }

    fn approved(&self) -> io::Result<bool> {
        let approval = value(&self.approval)?;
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
}

impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        let Some(command) = value(&self.run)? else {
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
        self.approved()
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
                .create(&self.run)?
                .set_string(NAME, format!("\"{path}\""))?;
            // Leave Run in place so the user can enable it in Task Manager.
            if !self.approved()? {
                return Err(io::Error::other(ApprovalBlocked));
            }
            Ok(())
        } else {
            remove_value(&self.run)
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
        Err(error) if registry_entry_missing(&error) => Ok(None),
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
        Err(error) if registry_entry_missing(&error) => Ok(()),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::autostart::change;

    struct TestKeys {
        path: String,
        _unique_dir: tempfile::TempDir,
    }

    impl TestKeys {
        fn new() -> Self {
            let unique_dir = tempfile::tempdir().unwrap();
            let suffix = unique_dir.path().file_name().unwrap().to_str().unwrap();
            Self {
                path: format!(r"Software\rs-timelog-autostart-test-{suffix}"),
                _unique_dir: unique_dir,
            }
        }

        fn backend(&self) -> Native {
            Native {
                run: format!(r"{}\Run", self.path),
                approval: format!(r"{}\StartupApproved\Run", self.path),
            }
        }
    }

    impl Drop for TestKeys {
        fn drop(&mut self) {
            if let Err(error) = CURRENT_USER
                .remove_tree(&self.path)
                .map_err(io::Error::from)
                && !registry_entry_missing(&error)
            {
                if std::thread::panicking() {
                    eprintln!("Could not clean up the test registry tree: {error}");
                } else {
                    panic!("Could not clean up the test registry tree: {error}");
                }
            }
        }
    }

    #[test]
    fn registration_works_with_missing_keys_and_values() {
        let keys = TestKeys::new();
        let backend = keys.backend();
        assert!(!backend.enabled().unwrap());
        backend.set_enabled(false).unwrap();

        // A fresh user can lack both the Run and the approval keys.
        assert!(change(&backend, true).error.is_none());
        assert!(backend.enabled().unwrap());
        let run = CURRENT_USER.open(&backend.run).unwrap();
        assert_eq!(
            run.get_string(NAME).unwrap(),
            format!("\"{}\"", std::env::current_exe().unwrap().display())
        );

        assert!(change(&backend, false).error.is_none());
        assert!(!backend.enabled().unwrap());
        // The key exists now, but deleting the already-missing value still succeeds.
        backend.set_enabled(false).unwrap();

        // Windows also treats a missing approval value within an existing key as allowed.
        let approval = CURRENT_USER.create(&backend.approval).unwrap();
        let run = CURRENT_USER.create(&backend.run).unwrap();
        run.set_string(NAME, r#""C:\Synthetic App\rs-timelog.exe""#)
            .unwrap();
        assert!(backend.enabled().unwrap());
        approval.set_u32(NAME, 2).unwrap();
        assert!(backend.enabled().is_err());
    }

    #[test]
    fn rejection_survives_enable() {
        use crate::dto::{AutostartStatus, MessageCode};
        for existing in [false, true] {
            let keys = TestKeys::new();
            let backend = keys.backend();
            if existing {
                CURRENT_USER
                    .create(&backend.run)
                    .unwrap()
                    .set_string(NAME, r#""C:\Synthetic App\rs-timelog.exe""#)
                    .unwrap();
            }
            let approval = CURRENT_USER.create(&backend.approval).unwrap();
            let rejected = [3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
            approval.set_bytes(NAME, Type::Bytes, &rejected).unwrap();
            let result = change(&backend, true);
            assert!(matches!(result.status, AutostartStatus::Disabled));
            assert!(matches!(
                result.error.unwrap().code,
                MessageCode::AutostartApprovalWindows
            ));
            assert_eq!(&*approval.get_value(NAME).unwrap(), &rejected);
            assert!(value(&backend.run).unwrap().is_some());
            backend.set_enabled(false).unwrap();
            assert!(value(&backend.run).unwrap().is_none());
            assert_eq!(&*approval.get_value(NAME).unwrap(), &rejected);
        }
    }
}
