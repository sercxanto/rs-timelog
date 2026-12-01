//! The login registration used by the preferences transaction.
use std::io;

pub(crate) trait Backend: Send + Sync {
    fn enabled(&self) -> io::Result<bool>;
    fn set_enabled(&self, enabled: bool) -> io::Result<()>;
}

#[derive(Debug)]
pub(crate) enum ApplyError<E> {
    System(io::Error),
    Save(E),
    RolledBack { save: E, rollback: io::Result<()> },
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
    checked_set(backend, desired).map_err(ApplyError::System)?;
    save().map_err(|save| ApplyError::RolledBack {
        save,
        rollback: checked_set(backend, previous),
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

#[cfg(target_os = "macos")]
pub(crate) struct Native(pub tauri::AppHandle);

#[cfg(target_os = "macos")]
impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        use tauri_plugin_autostart::ManagerExt;
        self.0.autolaunch().is_enabled().map_err(io::Error::other)
    }

    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        use tauri_plugin_autostart::ManagerExt;
        let manager = self.0.autolaunch();
        if enabled {
            manager.enable()
        } else {
            manager.disable()
        }
        .map_err(io::Error::other)
    }
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::Native;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::Native;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    pub(crate) struct Fake {
        pub(crate) state: Arc<Mutex<FakeState>>,
    }

    #[derive(Default)]
    pub(crate) struct FakeState {
        pub(crate) enabled: bool,
        pub(crate) writes: Vec<bool>,
        pub(crate) fail_read: bool,
        pub(crate) fail_write: Option<bool>,
    }

    impl Backend for Fake {
        fn enabled(&self) -> io::Result<bool> {
            let state = self.state.lock().unwrap();
            if state.fail_read {
                return Err(io::Error::other("status failed"));
            }
            Ok(state.enabled)
        }

        fn set_enabled(&self, enabled: bool) -> io::Result<()> {
            let mut state = self.state.lock().unwrap();
            state.writes.push(enabled);
            if state.fail_write == Some(enabled) {
                return Err(io::Error::other("registration failed"));
            }
            state.enabled = enabled;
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
}
