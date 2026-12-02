//! The application menu, in the chosen app language.

use tauri::{
    AppHandle, Emitter,
    menu::{Menu, MenuEvent, MenuItem, Submenu},
};
use timelog_core::Language;

use crate::{MAIN_WINDOW_LABEL, desktop};

const ACTION_EVENT: &str = "application-menu-action";
const QUIT: &str = "app-quit";
#[cfg(target_os = "macos")]
const SHOW_WINDOW: &str = "app-show-window";
const ACTIONS: [&str; 5] = ["editor", "reload", "reports", "settings", "about"];

pub(crate) fn update(app: &AppHandle, language: Language, ready: bool) {
    if let Err(error) = install(app, language, ready) {
        log::warn!("Could not set the application menu: {error}");
    }
}

fn install(app: &AppHandle, language: Language, ready: bool) -> tauri::Result<()> {
    let (title, titles, quit) = match language {
        Language::En => (
            "Application",
            [
                "Open in editor",
                "Reload log",
                "Reports…",
                "Settings…",
                "About rs-timelog",
            ],
            "Quit rs-timelog",
        ),
        Language::De => (
            "Anwendung",
            [
                "Datei im Editor öffnen",
                "Log neu einlesen",
                "Berichte…",
                "Einstellungen…",
                "Über rs-timelog",
            ],
            "rs-timelog beenden",
        ),
    };
    let title = if cfg!(target_os = "macos") {
        "rs-timelog"
    } else {
        title
    };
    let actions = Submenu::new(app, title, true)?;
    for (action, label) in ACTIONS.into_iter().zip(titles) {
        let shortcut = (cfg!(target_os = "macos") && action == "settings").then_some("Cmd+,");
        actions.append(&MenuItem::with_id(app, action, label, ready, shortcut)?)?;
    }
    actions.append(&MenuItem::with_id(
        app,
        QUIT,
        quit,
        true,
        Some("CmdOrCtrl+Q"),
    )?)?;
    #[cfg(target_os = "macos")]
    let menu = mac_menu(app, language, &actions)?;
    #[cfg(not(target_os = "macos"))]
    let menu = Menu::with_items(app, &[&actions])?;
    app.set_menu(menu)?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn mac_menu(
    app: &AppHandle,
    language: Language,
    actions: &Submenu<tauri::Wry>,
) -> tauri::Result<Menu<tauri::Wry>> {
    use tauri::menu::{PredefinedMenuItem as Item, WINDOW_SUBMENU_ID};

    let [
        edit,
        undo,
        redo,
        cut,
        copy,
        paste,
        select_all,
        window,
        minimize,
        close,
        show,
    ] = match language {
        Language::En => [
            "Edit",
            "Undo",
            "Redo",
            "Cut",
            "Copy",
            "Paste",
            "Select All",
            "Window",
            "Minimize",
            "Close Window",
            "Show Window",
        ],
        Language::De => [
            "Bearbeiten",
            "Widerrufen",
            "Wiederholen",
            "Ausschneiden",
            "Kopieren",
            "Einfügen",
            "Alles auswählen",
            "Fenster",
            "Minimieren",
            "Fenster schließen",
            "Fenster zeigen",
        ],
    };
    let edit = Submenu::with_items(
        app,
        edit,
        true,
        &[
            &Item::undo(app, Some(undo))?,
            &Item::redo(app, Some(redo))?,
            &Item::separator(app)?,
            &Item::cut(app, Some(cut))?,
            &Item::copy(app, Some(copy))?,
            &Item::paste(app, Some(paste))?,
            &Item::select_all(app, Some(select_all))?,
        ],
    )?;
    let window = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        window,
        true,
        &[
            &Item::minimize(app, Some(minimize))?,
            &Item::close_window(app, Some(close))?,
            &Item::separator(app)?,
            // A custom application action also works with no key window.
            &MenuItem::with_id(app, SHOW_WINDOW, show, true, Some("Control+0"))?,
        ],
    )?;
    Menu::with_items(app, &[actions, &edit, &window])
}

pub(crate) fn handle_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        QUIT => desktop::quit_app(app.clone()),
        #[cfg(target_os = "macos")]
        SHOW_WINDOW => desktop::focus_main_window(app),
        action if ACTIONS.contains(&action) => emit_action(app, action),
        _ => {}
    }
}

pub(crate) fn emit_action(app: &AppHandle, action: &str) {
    if let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, ACTION_EVENT, action) {
        log::warn!("Could not deliver the desktop action {action}: {error}");
    }
}
