//! Main window lifecycle: closing destroys it (the engine keeps running),
//! opening recreates it. A new window reads the snapshot, then listens.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::shell::Shell;

/// Label of the main window.
pub const MAIN: &str = "main";

/// Shows the main window, creating it if it was destroyed.
pub fn open(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    // Not managed yet if a second launch arrives during start-up.
    let Some(shell) = app.try_state::<Shell>().map(|shell| shell.inner().clone()) else {
        return;
    };
    let built = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("Anyvox")
        .inner_size(420.0, 640.0)
        .min_inner_size(360.0, 480.0)
        .build();
    match built {
        Ok(window) => {
            log::info!("window opened");
            // A destroyed window can no longer unsubscribe by itself.
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    let _ = shell.levels().unsubscribe(MAIN);
                    log::info!("window destroyed");
                }
            });
        }
        Err(error) => log::error!("window creation failed: {error}"),
    }
}
