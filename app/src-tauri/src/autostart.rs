//! The login registration used by the preferences transaction.
use std::io;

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
pub(crate) struct Native(pub tauri::AppHandle);

#[cfg(target_os = "macos")]
impl Backend for Native {
    fn enabled(&self) -> io::Result<bool> {
        use tauri_plugin_autostart::ManagerExt;
        self.0.autolaunch().is_enabled().map_err(io::Error::other)
    }

    fn capture(&self) -> io::Result<Restore<'_>> {
        let path = dirs::home_dir()
            .ok_or_else(|| io::Error::other("Home directory is unavailable"))?
            .join("Library/LaunchAgents/rs-timelog.plist");
        let previous = registration_file::Snapshot::read(&path)?;
        if matches!(previous, registration_file::Snapshot::Link(_)) {
            return Err(io::Error::other(
                "Replacing a linked launch agent is unsupported",
            ));
        }
        Ok(Box::new(move || previous.restore(&path)))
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
        pub(crate) fail_after_write: bool,
        pub(crate) fail_read_after_write: bool,
        pub(crate) on_write: Option<Box<dyn FnOnce() + Send>>,
    }

    impl Backend for Fake {
        fn enabled(&self) -> io::Result<bool> {
            let mut state = self.state.lock().unwrap();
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
            state.enabled = enabled;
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
}
