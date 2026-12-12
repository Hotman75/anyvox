//! Settings window: opened from the main window's gear, on a given section.
//! A second request brings it forward and switches the section.
//!
//! Requests are serialized, so two at once never build two windows, and
//! the last requested section is kept: a window still loading reads it
//! once it listens, as the event sent meanwhile reached nobody.

use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Label of the settings window.
pub const SETTINGS: &str = "settings";

/// Event telling an open settings window which section to show.
pub const SECTION_EVENT: &str = "settings:section";

/// Sections the interface knows.
pub const SECTIONS: &[&str] = &["general", "audio", "voice", "key", "usage"];

const WIDTH: f64 = 780.0;
const HEIGHT: f64 = 680.0;
const MIN_WIDTH: f64 = 640.0;
const MIN_HEIGHT: f64 = 520.0;

/// Whether `section` is one the interface knows.
pub fn is_section(section: &str) -> bool {
    SECTIONS.contains(&section)
}

/// Last section requested; held while a request opens the window.
#[derive(Debug)]
pub struct SettingsRequests(Mutex<String>);

impl Default for SettingsRequests {
    fn default() -> Self {
        Self(Mutex::new(SECTIONS[0].to_owned()))
    }
}

impl SettingsRequests {
    /// The last section requested.
    pub fn current(&self) -> String {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Shows the settings window on `section`, creating it if needed.
pub fn open(app: &AppHandle, requests: &SettingsRequests, section: &str) {
    let mut current = requests.0.lock().unwrap_or_else(PoisonError::into_inner);
    section.clone_into(&mut current);
    if let Some(window) = app.get_webview_window(SETTINGS) {
        let _ = app.emit_to(SETTINGS, SECTION_EVENT, section);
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
        .build();
    match built {
        Ok(_) => log::info!("settings window opened"),
        Err(error) => log::error!("settings window creation failed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_start_on_the_first_section() {
        assert_eq!(SettingsRequests::default().current(), SECTIONS[0]);
    }

    #[test]
    fn only_known_sections_pass() {
        assert!(is_section("key"));
        assert!(!is_section("../index"));
        assert!(!is_section(""));
    }
}
