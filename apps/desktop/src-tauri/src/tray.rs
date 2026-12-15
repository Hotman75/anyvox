//! Notification-area icon. Left click or "Open" shows the main window (in
//! place of the floating bubble); the menu also starts or stops translation
//! and opens the settings. "Quit" exits the application (the only way to
//! stop the engine), after asking when a recording waits unsaved.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Result, Wry};

use crate::labels::TrayLabels;
use crate::settings_window::{self, SettingsRequests};
use crate::shell::Shell;
use crate::{floating, outside_toggle, quit};

const OPEN: &str = "open";
const TOGGLE: &str = "toggle";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

/// The menu item that starts or stops translation, with both its labels.
struct ToggleItem {
    item: MenuItem<Wry>,
    start: String,
    stop: String,
}

/// Creates the tray icon.
pub fn build(app: &AppHandle, labels: &TrayLabels) -> Result<()> {
    let open = MenuItem::with_id(app, OPEN, &labels.open, true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, TOGGLE, &labels.start, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, SETTINGS, &labels.settings, true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, QUIT, &labels.quit, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &settings, &separator, &quit])?;
    let quit_labels = labels.clone();
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip(&labels.tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            OPEN => floating::to_main(app),
            TOGGLE => outside_toggle::toggle(app),
            SETTINGS => open_settings(app),
            QUIT => {
                log::info!("quit requested from the tray");
                quit::request(app, &quit_labels);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                floating::to_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(ToggleItem {
        item: toggle,
        start: labels.start.clone(),
        stop: labels.stop.clone(),
    });
    // Translation may have been switched before the item was there.
    refresh(app);
    Ok(())
}

/// Makes the menu say what it does now: start or stop. Only posts to the
/// main thread, where menus live, so the caller never waits for it.
pub fn refresh(app: &AppHandle) {
    let handle = app.clone();
    let posted = app.run_on_main_thread(move || {
        let (Some(toggle), Some(shell)) = (
            handle.try_state::<ToggleItem>(),
            handle.try_state::<Shell>(),
        ) else {
            return;
        };
        let on = shell.engine().snapshot().translation_enabled;
        let label = if on { &toggle.stop } else { &toggle.start };
        if toggle.item.set_text(label).is_err() {
            log::warn!("tray menu not updated");
        }
    });
    if posted.is_err() {
        log::debug!("tray menu not updated: the application is closing");
    }
}

/// Opens the settings, from another thread: a command opening them at the
/// same time waits for the main thread.
fn open_settings(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(requests) = app.try_state::<SettingsRequests>() {
            settings_window::open(&app, &requests, settings_window::SECTIONS[0]);
        }
    });
}
