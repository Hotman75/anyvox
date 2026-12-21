//! Notification-area icon. Left click or "Open" shows the main window (in
//! place of the floating bubble); the menu also starts or stops translation,
//! pauses or resumes it, and opens the settings (its texts: [`crate::tray_menu`]). "Quit" exits
//! the application (the only way to stop the engine), after asking when a
//! recording waits unsaved.

use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Result};

use crate::settings_page;
use crate::settings_requests::SettingsRequests;
use crate::shell::Shell;
use crate::tray_menu::{self, OPEN, PAUSE, QUIT, SETTINGS, TOGGLE, TRAY, TrayMenu};
use crate::tray_texts::TrayTexts;
use crate::{floating, outside_toggle, quit};

/// Creates the tray icon. The [`Shell`] is managed already.
pub fn build(app: &AppHandle) -> Result<()> {
    let state = tray_menu::state(&app.state::<Shell>());
    let tooltip = TrayTexts::of(&state).tooltip;
    let (items, menu) = TrayMenu::new(app, state)?;
    let mut tray = TrayIconBuilder::with_id(TRAY)
        .tooltip(&tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => floating::to_main(app),
            TOGGLE => outside_toggle::toggle(app),
            PAUSE => outside_toggle::toggle_pause(app),
            SETTINGS => open_settings(app),
            QUIT => {
                log::info!("quit requested from the tray");
                quit::request(app);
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
    app.manage(items);
    // Something may have changed before the items were there.
    tray_menu::refresh(app);
    Ok(())
}

/// Opens the settings, from another thread: a command opening them at the
/// same time waits for the main thread.
fn open_settings(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(requests) = app.try_state::<SettingsRequests>() {
            settings_page::open(&app, &requests, settings_page::SECTIONS[0]);
        }
    });
}
