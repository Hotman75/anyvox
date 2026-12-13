//! Notification-area icon: left click or "Open" shows the main window (in
//! place of the floating bubble), "Quit" exits the application (the only
//! way to stop the engine), after asking when a recording waits unsaved.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Result};

use crate::labels::TrayLabels;
use crate::{floating, quit};

const OPEN: &str = "open";
const QUIT: &str = "quit";

/// Creates the tray icon.
pub fn build(app: &AppHandle, labels: &TrayLabels) -> Result<()> {
    let open = MenuItem::with_id(app, OPEN, &labels.open, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, &labels.quit, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let quit_labels = labels.clone();
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip(&labels.tooltip)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            OPEN => floating::to_main(app),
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
    Ok(())
}
