//! Main window lifecycle: closing destroys it (the engine keeps running),
//! opening recreates it. A new window reads the snapshot, then listens.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::commands::mode;
use crate::shell::Shell;

/// Label of the main window.
pub const MAIN: &str = "main";

/// Size of the main window, in logical pixels.
const MAIN_WIDTH: f64 = 360.0;
const MAIN_HEIGHT: f64 = 600.0;
const MAIN_MIN_HEIGHT: f64 = 520.0;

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
        .inner_size(MAIN_WIDTH, MAIN_HEIGHT)
        .min_inner_size(MAIN_WIDTH, MAIN_MIN_HEIGHT)
        // The interface draws its own title bar.
        .decorations(false)
        .build();
    match built {
        Ok(window) => {
            log::info!("window opened");
            // A destroyed window can no longer unsubscribe by itself, nor
            // stop the walkthrough's "try my voice".
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed) {
                    let _ = shell.levels().unsubscribe(MAIN);
                    if mode::window_closed(&shell, MAIN).is_err() {
                        log::warn!("window destroyed: mode not reset");
                    }
                    log::info!("window destroyed");
                }
            });
        }
        Err(error) => log::error!("window creation failed: {error}"),
    }
}
