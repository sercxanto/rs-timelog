//! Desktop window, Dock and tray actions.

use tauri::{
    AppHandle, Manager, Window, WindowEvent,
    menu::{Menu, MenuEvent, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use timelog_core::Language;

use crate::{MAIN_WINDOW_LABEL, app_menu, state::AppState};

const SHOW_WINDOW: &str = "tray-show-window";
const OPEN_EDITOR: &str = "tray-open-editor";
const QUIT: &str = "tray-quit";

enum WindowRequest {
    Close {
        macos: bool,
        close_to_tray: bool,
        tray_available: bool,
    },
    Quit,
}

#[derive(Debug, PartialEq, Eq)]
enum WindowAction {
    Hide,
    Quit,
}

fn window_action(request: WindowRequest) -> WindowAction {
    match request {
        WindowRequest::Close {
            macos,
            close_to_tray,
            tray_available,
        } if macos || (close_to_tray && tray_available) => WindowAction::Hide,
        _ => WindowAction::Quit,
    }
}

pub(crate) fn handle_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != MAIN_WINDOW_LABEL {
        return;
    }
    let WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let app = window.app_handle();
    let close_to_tray = app.state::<AppState>().lock().settings.close_to_tray;
    api.prevent_close();
    handle_request(
        app,
        WindowRequest::Close {
            macos: cfg!(target_os = "macos"),
            close_to_tray,
            tray_available: app.try_state::<TrayMenu>().is_some(),
        },
    );
}

#[tauri::command]
pub(crate) fn desktop_platform() -> &'static str {
    std::env::consts::OS
}

#[tauri::command]
pub(crate) fn quit_app(app: AppHandle) {
    handle_request(&app, WindowRequest::Quit);
}

fn handle_request(app: &AppHandle, request: WindowRequest) {
    match window_action(request) {
        WindowAction::Hide => {
            if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL)
                && let Err(error) = window.hide()
            {
                log::warn!("Could not hide the main window: {error}");
            }
        }
        // Quitting does not require a visible window, a tray or saved settings.
        WindowAction::Quit => app.exit(0),
    }
}

/// Brings the same window forward from the menu, tray, Dock, or a second launch.
pub(crate) fn focus_main_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        log::warn!("There is no window {MAIN_WINDOW_LABEL} to bring forward");
        return;
    };
    if let Err(error) = window.unminimize() {
        log::warn!("Could not restore the window: {error}");
    }
    if let Err(error) = window.show() {
        log::warn!("Could not show the window: {error}");
    }
    if let Err(error) = window.set_focus() {
        log::warn!("Could not focus the window: {error}");
    }
    // A window that already had focus does not get a new native focus event.
    app_menu::emit_action(app, "show");
}

pub(crate) fn handle_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        SHOW_WINDOW => focus_main_window(app),
        OPEN_EDITOR => {
            focus_main_window(app);
            app_menu::emit_action(app, "tray-editor");
        }
        QUIT => quit_app(app.clone()),
        _ => app_menu::handle_event(app, event),
    }
}

pub(crate) fn setup(app: &AppHandle) {
    let (language, ready) = menu_state(app);
    app_menu::update(app, language, ready);
    match TrayMenu::create(app, language, ready) {
        Ok(tray) => {
            app.manage(tray);
        }
        Err(error) => log::warn!("Could not create the tray icon: {error}"),
    }
}

pub(crate) fn update_menus(app: &AppHandle) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || {
        let (language, ready) = menu_state(&handle);
        app_menu::update(&handle, language, ready);
        if let Some(tray) = handle.try_state::<TrayMenu>()
            && let Err(error) = tray.update(language, ready)
        {
            log::warn!("Could not update the tray menu: {error}");
        }
    }) {
        log::warn!("Could not schedule the menu update: {error}");
    }
}

fn menu_state(app: &AppHandle) -> (Language, bool) {
    let state = app.state::<AppState>();
    let config = state.lock();
    (config.language(), config.first_start.is_none())
}

struct TrayMenu {
    show: MenuItem<tauri::Wry>,
    editor: MenuItem<tauri::Wry>,
    quit: MenuItem<tauri::Wry>,
}

impl TrayMenu {
    fn create(app: &AppHandle, language: Language, ready: bool) -> tauri::Result<Self> {
        let icon = app
            .default_window_icon()
            .ok_or_else(|| tauri::Error::AssetNotFound("default window icon".into()))?;
        let [show, editor, quit] = Self::labels(language);
        let items = Self {
            show: MenuItem::with_id(app, SHOW_WINDOW, show, true, None::<&str>)?,
            editor: MenuItem::with_id(app, OPEN_EDITOR, editor, ready, None::<&str>)?,
            quit: MenuItem::with_id(app, QUIT, quit, true, None::<&str>)?,
        };
        let menu = Menu::with_items(app, &[&items.show, &items.editor, &items.quit])?;
        let tray = TrayIconBuilder::new()
            .icon(icon.clone())
            .tooltip("rs-timelog")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_tray_icon_event(|tray, event| {
                if matches!(
                    event,
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                ) {
                    focus_main_window(tray.app_handle());
                }
            });
        // libappindicator panics when its shared library cannot be loaded.
        // Tauri builds the tray inline here since setup runs on the main thread.
        #[cfg(target_os = "linux")]
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tray.build(app)))
            .map_err(|_| tauri::Error::AssetNotFound("AppIndicator library".into()))??;
        #[cfg(not(target_os = "linux"))]
        tray.build(app)?;
        Ok(items)
    }

    fn update(&self, language: Language, ready: bool) -> tauri::Result<()> {
        // Linux keeps the original menu, so change its items in place.
        let [show, editor, quit] = Self::labels(language);
        self.show.set_text(show)?;
        self.editor.set_text(editor)?;
        self.editor.set_enabled(ready)?;
        self.quit.set_text(quit)?;
        Ok(())
    }

    fn labels(language: Language) -> [&'static str; 3] {
        match language {
            Language::En => ["Show window", "Open in editor", "Quit"],
            Language::De => ["Fenster zeigen", "Datei im Editor öffnen", "Beenden"],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{WindowAction, WindowRequest, window_action};

    #[test]
    fn closing_uses_platform_preference_and_tray_availability() {
        use WindowAction::{Hide, Quit};
        for (macos, close_to_tray, tray_available, expected) in [
            (false, false, false, Quit),
            (false, false, true, Quit),
            (false, true, false, Quit),
            (false, true, true, Hide),
            (true, false, false, Hide),
            (true, false, true, Hide),
            (true, true, false, Hide),
            (true, true, true, Hide),
        ] {
            assert_eq!(
                window_action(WindowRequest::Close {
                    macos,
                    close_to_tray,
                    tray_available,
                }),
                expected,
                "macOS={macos}, close-to-tray={close_to_tray}, tray={tray_available}",
            );
        }
    }

    #[test]
    fn an_explicit_quit_always_exits() {
        assert_eq!(window_action(WindowRequest::Quit), WindowAction::Quit);
    }
}
