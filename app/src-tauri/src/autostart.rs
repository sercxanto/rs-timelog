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

pub(crate) trait Backend: Send + Sync {
    fn enabled(&self) -> io::Result<bool>;
    fn set_enabled(&self, enabled: bool) -> io::Result<()>;
}

fn change_message(error: &io::Error) -> MessageView {
    #[cfg(target_os = "windows")]
    if error
        .get_ref()
        .is_some_and(|source| source.is::<windows::ApprovalBlocked>())
    {
        return MessageView::new(MessageCode::AutostartApprovalWindows);
    }
    #[cfg(any(target_os = "macos", test))]
    if error
        .get_ref()
        .is_some_and(|source| source.is::<launch_agent::ApprovalBlocked>())
    {
        return MessageView::new(MessageCode::AutostartApprovalMac);
    }
    #[cfg(target_os = "macos")]
    if error
        .get_ref()
        .is_some_and(|source| source.is::<macos::TemporaryTarget>())
    {
        return MessageView::new(MessageCode::AutostartTemporaryMac);
    }
    MessageView::new(MessageCode::AutostartChange).with_detail(error)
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
mod tests {
    use super::*;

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
    struct Fake {
        state: Arc<Mutex<FakeState>>,
    }

    #[derive(Default)]
    struct FakeState {
        reads: usize,
        ignore_write: bool,
        enabled: bool,
        writes: Vec<bool>,
        fail_read: bool,
        fail_after_write: bool,
        fail_read_after_write: bool,
        on_write: Option<Box<dyn FnOnce() + Send>>,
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

        fn set_enabled(&self, enabled: bool) -> io::Result<()> {
            let mut state = self.state.lock().unwrap();
            state.writes.push(enabled);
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
