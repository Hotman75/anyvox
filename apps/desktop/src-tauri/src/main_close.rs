//! Closing the main window (its close button, Alt+F4), as the user chose in
//! the settings: the window goes and Anyvox keeps running in the tray (the
//! default), or Anyvox quits as "Quit" from the tray does, asking first
//! while a recording is at stake ("Keep it" leaves the window open).

use anyvox_core::config::close_action::CloseAction;
use tauri::{AppHandle, CloseRequestApi, Manager};

use crate::labels;
use crate::quit;
use crate::shell::Shell;

/// Applies the chosen close action to a close request of the main window.
pub fn on_close_requested(app: &AppHandle, api: &CloseRequestApi) {
    let Some(shell) = app.try_state::<Shell>() else {
        return;
    };
    let snapshot = shell.engine().snapshot();
    let settings = &snapshot.settings;
    if settings.close_action != CloseAction::Quit {
        return;
    }
    // The window stays until the application exits: kept if the user
    // keeps the recording.
    api.prevent_close();
    log::info!("quit requested by closing the window");
    let labels = labels::tray_labels(settings.ui_language.as_ref().map(|l| l.as_str()));
    quit::request(app, &labels);
}
