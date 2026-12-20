//! Personal login registration, independent of the settings file.
use crate::dto::{AutostartChange, AutostartStatus, MessageCode, MessageView};
use std::{
    io,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, async_runtime::spawn_blocking};

#[derive(Clone)]
pub(crate) struct Registration(Arc<Mutex<Box<dyn Backend>>>);

impl Registration {
    pub(crate) fn new(backend: impl Backend + 'static) -> Self {
        Self(Arc::new(Mutex::new(Box::new(backend))))
    }

    fn read(&self) -> AutostartStatus {
        match self.0.lock() {
            Ok(backend) => status(backend.as_ref()),
            Err(_) => unavailable(),
        }
    }

    fn set(&self, enabled: bool) -> AutostartChange {
        match self.0.lock() {
            Ok(backend) => change(backend.as_ref(), enabled),
            Err(_) => unavailable_change(),
        }
    }
}

#[tauri::command]
pub(crate) async fn get_autostart_status(app: AppHandle) -> AutostartStatus {
    let registration = app.state::<Registration>().inner().clone();
    spawn_blocking(move || registration.read())
        .await
        .unwrap_or_else(|_| unavailable())
}

#[tauri::command]
pub(crate) async fn set_autostart(app: AppHandle, enabled: bool) -> AutostartChange {
    let registration = app.state::<Registration>().inner().clone();
    spawn_blocking(move || registration.set(enabled))
        .await
        .unwrap_or_else(|_| unavailable_change())
}

fn unavailable() -> AutostartStatus {
    AutostartStatus::Unavailable(MessageView::new(MessageCode::AutostartStatusRead))
}

fn unavailable_change() -> AutostartChange {
    AutostartChange {
        status: unavailable(),
        error: None,
    }
}

fn status(backend: &dyn Backend) -> AutostartStatus {
    match backend.enabled() {
        Ok(true) => AutostartStatus::Enabled,
        Ok(false) => AutostartStatus::Disabled,
        Err(error) => AutostartStatus::Unavailable(
            MessageView::new(MessageCode::AutostartStatusRead).with_detail(error),
        ),
    }
}

fn change(backend: &dyn Backend, enabled: bool) -> AutostartChange {
    let needs_change = |current: &AutostartStatus| match current {
        AutostartStatus::Enabled => !enabled,
        AutostartStatus::Disabled => enabled,
        AutostartStatus::Unavailable(_) => false,
    };
    let current = status(backend);
    if !needs_change(&current) {
        return AutostartChange {
            status: current,
            error: None,
        };
    }
    let write = backend.set_enabled(enabled);
    let status = status(backend);
    let error = match write {
        Err(error) => Some(change_message(&error)),
        Ok(()) if needs_change(&status) => Some(MessageView::new(MessageCode::AutostartChange)),
        Ok(()) => None,
    };
    AutostartChange { status, error }
}

pub(crate) type Restore<'a> = Box<dyn FnOnce() -> io::Result<()> + 'a>;

pub(crate) trait Backend: Send + Sync {
    fn enabled(&self) -> io::Result<bool>;
    fn capture(&self) -> io::Result<Restore<'_>>;
    fn set_enabled(&self, enabled: bool) -> io::Result<()>;
}

#[derive(Debug)]
pub(crate) enum ApplyError<E> {
    System(io::Error),
    SystemRollback {
        system: io::Error,
        rollback: io::Error,
    },
    Save(E),
    RolledBack {
        save: E,
        rollback: io::Result<()>,
    },
}

pub(crate) fn change_message(error: &io::Error) -> crate::dto::MessageView {
    use crate::dto::{MessageCode, MessageView};
    #[cfg(target_os = "macos")]
    if error
        .get_ref()
        .is_some_and(|source| source.is::<macos::TemporaryTarget>())
    {
        return MessageView::new(MessageCode::AutostartTemporaryMac);
    }
    MessageView::new(MessageCode::AutostartChange).with_detail(error)
}

pub(crate) fn apply<E>(
    backend: &dyn Backend,
    desired: bool,
    save: impl FnOnce() -> Result<(), E>,
) -> Result<(), ApplyError<E>> {
    let previous = backend.enabled().map_err(ApplyError::System)?;
    if previous == desired {
        return save().map_err(ApplyError::Save);
    }
    let restore = backend.capture().map_err(ApplyError::System)?;
    let rollback = || {
        restore()?;
        if backend.enabled()? == previous {
            Ok(())
        } else {
            Err(io::Error::other(
                "System login startup did not return to its previous state",
            ))
        }
    };
    if let Err(system) = checked_set(backend, desired) {
        return Err(match rollback() {
            Ok(()) => ApplyError::System(system),
            Err(rollback) => ApplyError::SystemRollback { system, rollback },
        });
    }
    save().map_err(|save| ApplyError::RolledBack {
        save,
        rollback: rollback(),
    })
}

fn checked_set(backend: &dyn Backend, desired: bool) -> io::Result<()> {
    backend.set_enabled(desired)?;
    if backend.enabled()? == desired {
        Ok(())
    } else {
        Err(io::Error::other(
            "System login startup did not reach the requested state",
        ))
    }
}

#[cfg(unix)]
mod registration_file;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::Native;
#[cfg(any(target_os = "macos", test))]
mod launch_agent;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::Native;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::Native;
#[cfg(any(target_os = "windows", test))]
mod windows_approval;

#[cfg(any(target_os = "windows", test))]
fn registry_entry_missing(error: &io::Error) -> bool {
    // windows-registry wraps the Win32 status in an HRESULT, which windows-result
    // preserves as the raw OS error. Match only file and path absence.
    const FILE_NOT_FOUND: i32 = 0x8007_0002_u32 as i32;
    const PATH_NOT_FOUND: i32 = 0x8007_0003_u32 as i32;
    matches!(error.raw_os_error(), Some(FILE_NOT_FOUND | PATH_NOT_FOUND))
        || error.kind() == io::ErrorKind::NotFound
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn windows_registry_absence_is_distinct_from_other_hresult_failures() {
        for hresult in [0x8007_0002_u32, 0x8007_0003] {
            assert!(registry_entry_missing(&io::Error::from_raw_os_error(
                hresult as i32
            )));
        }
        for hresult in [0x8007_0005_u32, 0x8007_000D, 0x8000_0002] {
            assert!(!registry_entry_missing(&io::Error::from_raw_os_error(
                hresult as i32
            )));
        }
    }

    #[derive(Clone, Default)]
    pub(crate) struct Fake {
        pub(crate) state: Arc<Mutex<FakeState>>,
    }

    #[derive(Default)]
    pub(crate) struct FakeState {
        reads: usize,
        ignore_write: bool,
        pub(crate) enabled: bool,
        pub(crate) writes: Vec<bool>,
        pub(crate) fail_read: bool,
        pub(crate) fail_write: Option<bool>,
        pub(crate) fail_after_write: bool,
        pub(crate) fail_read_after_write: bool,
        pub(crate) on_write: Option<Box<dyn FnOnce() + Send>>,
    }

    impl Backend for Fake {
        fn enabled(&self) -> io::Result<bool> {
            let mut state = self.state.lock().unwrap();
            state.reads += 1;
            let failed_readback = state.enabled && std::mem::take(&mut state.fail_read_after_write);
            if state.fail_read || failed_readback {
                return Err(io::Error::other("status failed"));
            }
            Ok(state.enabled)
        }

        fn capture(&self) -> io::Result<Restore<'_>> {
            let previous = self.state.lock().unwrap().enabled;
            Ok(Box::new(move || {
                if previous != self.state.lock().unwrap().enabled {
                    self.set_enabled(previous)?;
                }
                Ok(())
            }))
        }

        fn set_enabled(&self, enabled: bool) -> io::Result<()> {
            let mut state = self.state.lock().unwrap();
            state.writes.push(enabled);
            if state.fail_write == Some(enabled) {
                return Err(io::Error::other("registration failed"));
            }
            if !state.ignore_write {
                state.enabled = enabled;
            }
            if let Some(on_write) = state.on_write.take() {
                on_write();
            }
            if std::mem::take(&mut state.fail_after_write) {
                return Err(io::Error::other("registration partially changed"));
            }
            Ok(())
        }
    }

    #[test]
    fn repeated_requests_avoid_writes_and_a_removed_entry_can_be_reconciled() {
        let fake = Fake::default();
        assert!(!fake.enabled().unwrap());
        for (request, changed) in [(true, true), (true, false), (false, true), (false, false)] {
            let before = fake.state.lock().unwrap().writes.len();
            apply(&fake, request, || Ok::<_, io::Error>(())).unwrap();
            assert_eq!(fake.enabled().unwrap(), request);
            assert_eq!(
                fake.state.lock().unwrap().writes.len(),
                before + usize::from(changed)
            );
        }
        apply(&fake, true, || Ok::<_, io::Error>(())).unwrap();
        fake.state.lock().unwrap().enabled = false;
        assert!(!fake.enabled().unwrap());
        apply(&fake, true, || Ok::<_, io::Error>(())).unwrap();
        assert_eq!(fake.state.lock().unwrap().writes, [true, false, true, true]);
    }

    #[test]
    fn unknown_status_or_write_failure_prevents_saving() {
        for fail_read in [true, false] {
            let fake = Fake::default();
            {
                let mut state = fake.state.lock().unwrap();
                state.fail_read = fail_read;
                state.fail_write = Some(true);
            }
            let mut saved = false;
            let result = apply(&fake, true, || {
                saved = true;
                Ok::<_, io::Error>(())
            });
            assert!(matches!(result, Err(ApplyError::System(_))));
            assert!(!saved);
            assert_eq!(
                fake.state.lock().unwrap().writes.len(),
                usize::from(!fail_read)
            );
        }
    }

    #[test]
    fn failures_after_the_system_mutates_restore_registration_without_saving() {
        for readback in [false, true] {
            let fake = Fake::default();
            {
                let mut state = fake.state.lock().unwrap();
                state.fail_after_write = !readback;
                state.fail_read_after_write = readback;
            }
            let result = apply(&fake, true, || panic!("settings must stay unchanged"));
            let _: Result<(), ApplyError<io::Error>> = result;
            assert!(!fake.enabled().unwrap(), "readback failure: {readback}");
            assert_eq!(fake.state.lock().unwrap().writes, [true, false]);
        }
    }

    #[test]
    fn persistence_failure_restores_and_verifies_previous_status() {
        let fake = Fake::default();
        let result = apply(&fake, true, || {
            assert!(fake.enabled().unwrap());
            Err("TOML write failed")
        });
        assert!(matches!(
            result,
            Err(ApplyError::RolledBack {
                save: "TOML write failed",
                rollback: Ok(())
            })
        ));
        assert!(!fake.enabled().unwrap());
        assert_eq!(fake.state.lock().unwrap().writes, [true, false]);
    }

    #[test]
    fn rollback_failure_retains_the_actual_registration_and_can_be_retried() {
        let fake = Fake::default();
        fake.state.lock().unwrap().fail_write = Some(false);
        let result = apply(&fake, true, || Err("TOML write failed"));
        assert!(matches!(
            result,
            Err(ApplyError::RolledBack {
                save: "TOML write failed",
                rollback: Err(_)
            })
        ));
        assert!(fake.enabled().unwrap());
        apply(&fake, true, || Ok::<_, io::Error>(())).unwrap();
        assert_eq!(fake.state.lock().unwrap().writes, [true, false]);
    }
    #[test]
    fn already_enabled_or_unreadable_skips_write() {
        for unreadable in [false, true] {
            let fake = Fake::default();
            fake.state.lock().unwrap().enabled = !unreadable;
            fake.state.lock().unwrap().fail_read = unreadable;
            let result = change(&fake, true);
            let state = fake.state.lock().unwrap();
            assert!(state.writes.is_empty());
            assert_eq!(state.reads, 1);
            assert!(result.error.is_none());
            if unreadable {
                assert!(matches!(result.status, AutostartStatus::Unavailable(_)));
            } else {
                assert!(matches!(result.status, AutostartStatus::Enabled));
            }
        }
    }

    #[test]
    fn write_failed_after_mutation() {
        let fake = Fake::default();
        fake.state.lock().unwrap().fail_after_write = true;
        let result = change(&fake, true);
        assert!(matches!(result.status, AutostartStatus::Enabled));
        assert!(result.error.is_some());
        assert_eq!(fake.state.lock().unwrap().writes, [true]);
    }

    #[test]
    fn both_failures_survive() {
        let fake = Fake::default();
        fake.state.lock().unwrap().fail_after_write = true;
        fake.state.lock().unwrap().fail_read_after_write = true;
        let result = change(&fake, true);
        assert!(matches!(result.status, AutostartStatus::Unavailable(_)));
        assert!(result.error.is_some());
    }

    #[test]
    fn ignored_write_reports_mismatch() {
        let fake = Fake::default();
        fake.state.lock().unwrap().ignore_write = true;
        let result = change(&fake, true);
        assert!(matches!(result.status, AutostartStatus::Disabled));
        assert!(result.error.is_some());
    }

    #[test]
    fn read_waits_for_change() {
        use std::{sync::mpsc, thread};
        let (started, writing) = mpsc::channel();
        let (release, paused) = mpsc::channel();
        let fake = Fake::default();
        fake.state.lock().unwrap().on_write = Some(Box::new(move || {
            started.send(()).unwrap();
            paused.recv().unwrap();
        }));
        let registration = Registration::new(fake);
        let writer = registration.clone();
        let write = thread::spawn(move || writer.set(true));
        writing.recv().unwrap();
        let reader = registration.clone();
        let read = thread::spawn(move || reader.read());
        assert!(registration.0.try_lock().is_err());
        release.send(()).unwrap();
        assert!(write.join().unwrap().error.is_none());
        assert!(matches!(read.join().unwrap(), AutostartStatus::Enabled));
    }
}
