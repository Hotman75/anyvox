//! Settings window: opened from the main window's gear, on a given section.
//! A second request brings it forward and switches the section.
//!
//! Requests are serialized, so two at once never build two windows, and
//! the last requested section is kept (see [`crate::settings_requests`]): a
//! window still loading reads it once it listens, as the event sent
//! meanwhile reached nobody.
//!
//! "Try my voice" is a section of this window: closing the window ends it,
//! as it ends the preview of a voice and the capture of a new shortcut.
//! Leaving it for another window ends that capture too: a page that crashed
//! meanwhile cannot do it.
//!
//! A new window opens over the application's window (see
//! [`crate::settings_placement`]); one already open stays where it is.

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::commands::mode;
use crate::settings_placement;
use crate::settings_requests::SettingsRequests;
use crate::shell::Shell;
use crate::toggle_shortcut::ToggleShortcut;
use crate::voices::Voices;

/// Label of the settings window.
pub const SETTINGS: &str = "settings";

/// Event telling an open settings window which section to show.
pub const SECTION_EVENT: &str = "settings:section";

/// Sections the interface knows.
pub const SECTIONS: &[&str] = &["general", "tryVoice", "audio", "voice", "key", "usage"];

const WIDTH: f64 = 780.0;
const HEIGHT: f64 = 680.0;
const MIN_WIDTH: f64 = 640.0;
const MIN_HEIGHT: f64 = 520.0;

/// Whether `section` is one the interface knows.
pub fn is_section(section: &str) -> bool {
    SECTIONS.contains(&section)
}

/// Shows the settings window on `section`, creating it if needed. Waits for
/// the main thread: call it from another one.
pub fn open(app: &AppHandle, requests: &SettingsRequests, section: &str) {
    requests.ask(section);
    let _turn = requests.take_turn();
    // Another request may have come while waiting: the last one wins.
    let section = requests.current();
    if let Some(window) = app.get_webview_window(SETTINGS) {
        let _ = app.emit_to(SETTINGS, SECTION_EVENT, &section);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let url = WebviewUrl::App(format!("index.html?view=settings&section={section}").into());
    let built = WebviewWindowBuilder::new(app, SETTINGS, url)
        .title("Anyvox")
        .inner_size(WIDTH, HEIGHT)
        .min_inner_size(MIN_WIDTH, MIN_HEIGHT)
        .decorations(false)
        // Placed below, once built: hidden until then, so it never shows
        // at the default place first.
        .visible(false)
        .build();
    match built {
        Ok(window) => {
            log::info!("settings window opened");
            settings_placement::place_over_app(app, &window, (WIDTH, HEIGHT));
            // Listening before it shows: no event of the shown window is missed.
            let shell = app.try_state::<Shell>().map(|shell| shell.inner().clone());
            let voices = app.try_state::<Voices>().map(|v| v.inner().clone());
            let handle = app.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Destroyed | WindowEvent::Focused(false)) {
                    resume_shortcut(&handle);
                }
                if !matches!(event, WindowEvent::Destroyed) {
                    return;
                }
                if let Some(voices) = &voices {
                    voices.stop_preview();
                }
                if let Some(shell) = &shell
                    && mode::window_closed(shell, SETTINGS).is_err()
                {
                    log::warn!("settings window closed: mode not reset");
                }
            });
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(error) => log::error!("settings window creation failed: {error}"),
    }
}

/// Takes the shortcut back if the window closed or lost the focus while a
/// new one was being pressed. From another thread: registering waits for
/// this one.
fn resume_shortcut(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(keys) = app.try_state::<ToggleShortcut>() {
            keys.resume();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_sections_pass() {
        assert!(is_section("key"));
        assert!(is_section("tryVoice"));
        assert!(!is_section("../index"));
        assert!(!is_section(""));
    }
}
