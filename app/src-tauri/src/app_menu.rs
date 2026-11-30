//! The application menu for the main window, in the chosen app language.

use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuEvent, MenuItem, Submenu},
};
use timelog_core::Language;

use crate::{MAIN_WINDOW_LABEL, state::AppState};

const ACTION_EVENT: &str = "application-menu-action";
const QUIT: &str = "app-quit";
const ACTIONS: [&str; 5] = ["editor", "reload", "reports", "settings", "about"];

pub(crate) fn update(app: &AppHandle) {
    let (language, ready) = {
        let state = app.state::<AppState>();
        let config = state.lock();
        (config.language(), config.first_start.is_none())
    };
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
        ],
    )?;
    Menu::with_items(app, &[actions, &edit, &window])
}

pub(crate) fn handle_event(app: &AppHandle, event: MenuEvent) {
    let action = event.id().as_ref();
    if action == QUIT {
        app.exit(0);
    } else if ACTIONS.contains(&action)
        && let Err(error) = app.emit_to(MAIN_WINDOW_LABEL, ACTION_EVENT, action)
    {
        log::warn!("Could not deliver the application menu action {action}: {error}");
    }
}
