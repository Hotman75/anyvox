//! Main window lifecycle: closing destroys it (the engine keeps running),
//! or quits if the user chose so (see [`crate::main_close`]); opening
//! recreates it where it last was (see [`crate::main_placement`]). A new
//! window reads the snapshot, then listens.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::commands::mode;
use crate::shell::Shell;
use crate::{main_close, main_placement, webview_process};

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
        // Placed below, once built: hidden until then, so it never shows
        // at the default place first.
        .visible(false)
        .build();
    match built {
        Ok(window) => {
            log::info!("window opened");
            // Its web view's browser process is Anyvox's own sound.
            webview_process::declare_own(&window);
            main_placement::restore(app, &window);
            // Listening before it shows: no event of the shown window is missed.
            let events = app.clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                    if let Some(main) = events.get_webview_window(MAIN) {
                        main_placement::remember(&main);
                    }
                }
                WindowEvent::CloseRequested { api, .. } => {
                    if let Some(main) = events.get_webview_window(MAIN) {
                        main_placement::remember(&main);
                    }
                    main_close::on_close_requested(&events, api);
                }
                // A destroyed window can no longer unsubscribe by itself,
                // nor stop the walkthrough's "try my voice".
                WindowEvent::Destroyed => {
                    let _ = shell.levels().unsubscribe(MAIN);
                    if mode::window_closed(&shell, MAIN).is_err() {
                        log::warn!("window destroyed: mode not reset");
                    }
                    log::info!("window destroyed");
                }
                _ => {}
            });
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(error) => log::error!("window creation failed: {error}"),
    }
}
