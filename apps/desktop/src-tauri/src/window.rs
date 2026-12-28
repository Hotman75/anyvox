//! Main window lifecycle: closing destroys it (the engine keeps running),
//! or quits if the user chose so (see [`crate::main_close`]); opening
//! recreates it where it last was, even at the next launch (see [`crate::main_placement`]). A new
//! window reads the snapshot, then listens.
//!
//! The settings are a page of this window: closing it ends "try my voice",
//! the preview of a voice and the capture of a new shortcut. Leaving it for
//! another window ends that capture too: a page that crashed meanwhile
//! cannot do it.

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::commands::mode;
use crate::reveal::{self, Reveal};
use crate::shell::Shell;
use crate::toggle_shortcut::{PauseShortcut, ToggleShortcut, TypedShortcut};
use crate::voices::Voices;
use crate::{
    main_close, main_fit, main_placement, text_visibility, webview_process, webview_recovery,
    window_places,
};

/// Label of the main window.
pub const MAIN: &str = "main";

/// Size of the main window, in logical pixels: what a call shows with
/// nothing to report. It grows with its content (see [`crate::main_fit`]).
pub const MAIN_WIDTH: f64 = 360.0;
const MAIN_HEIGHT: f64 = 520.0;
pub const MAIN_MIN_HEIGHT: f64 = 480.0;

/// Shows the main window, creating it if it was destroyed.
pub fn open(app: &AppHandle) {
    open_as(app, Reveal::Focused);
}

/// Shows the main window as `reveal` says, creating it if it was
/// destroyed. Only [`Reveal::Focused`] brings an existing one forward.
pub fn open_as(app: &AppHandle, reveal: Reveal) {
    if let Some(window) = app.get_webview_window(MAIN) {
        if reveal != Reveal::Focused {
            return;
        }
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        text_visibility::refresh(app, MAIN);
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
        // The interface also draws its rounded corners, the same on every
        // computer: Windows leaves them square without a graphics card. A
        // system shadow would show a square frame around them.
        .transparent(true)
        .shadow(false)
        // Placed below, once built: hidden until then, so it never shows
        // at the default place first.
        .visible(false)
        .build();
    match built {
        Ok(window) => {
            log::info!("window opened");
            // Its web view's browser process is Anyvox's own sound.
            webview_process::declare_own(&window);
            // Reloaded, or rebuilt, if its web view fails.
            webview_recovery::watch(&window);
            main_placement::restore(app, &window);
            // Listening before it shows: no event of the shown window is missed.
            let events = app.clone();
            window.on_window_event(move |event| match event {
                WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                    if let Some(main) = events.get_webview_window(MAIN) {
                        main_placement::remember(&main);
                    }
                    main_fit::resume(&events);
                    // Minimising and restoring resize it.
                    text_visibility::refresh(&events, MAIN);
                }
                WindowEvent::CloseRequested { api, .. } => {
                    if let Some(main) = events.get_webview_window(MAIN) {
                        main_placement::remember(&main);
                    }
                    main_close::on_close_requested(&events, api);
                }
                WindowEvent::Focused(false) => {
                    window_places::save(&events);
                    resume_shortcut(&events);
                }
                // A destroyed window can no longer unsubscribe by itself,
                // nor stop its "try my voice".
                WindowEvent::Destroyed => {
                    window_places::save(&events);
                    release_page(&events, &shell);
                    text_visibility::page_lost(&events, MAIN);
                    log::info!("window destroyed");
                }
                _ => {}
            });
            reveal::show(&window, reveal);
            text_visibility::page_opened(app, MAIN);
        }
        Err(error) => log::error!("window creation failed: {error}"),
    }
}

/// Releases what the window's page owned, when it can no longer do it
/// itself (the window is destroyed, or its web view failed): its level
/// meters, the capture of a new shortcut, the preview of a voice and its
/// "try my voice".
pub fn release_page(app: &AppHandle, shell: &Shell) {
    let _ = shell.levels().unsubscribe(MAIN);
    resume_shortcut(app);
    if let Some(voices) = app.try_state::<Voices>() {
        voices.stop_preview();
    }
    if mode::window_closed(shell, MAIN).is_err() {
        log::warn!("window page released: mode not reset");
    }
}

/// Takes the shortcuts back if the window closed or lost the focus while a
/// new one was being pressed. From another thread: registering waits for
/// this one.
fn resume_shortcut(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(keys) = app.try_state::<ToggleShortcut>() {
            keys.resume();
        }
        if let Some(keys) = app.try_state::<PauseShortcut>() {
            keys.resume();
        }
        if let Some(keys) = app.try_state::<TypedShortcut>() {
            keys.resume();
        }
    });
}
