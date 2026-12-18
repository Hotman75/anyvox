//! Settings: a page of the main window, opened on a given section from the
//! tray, the bubble or the main window itself.
//!
//! The section waits in [`crate::settings_requests`] and the window is told
//! to take it: one still loading takes it once it listens, as the event sent
//! meanwhile reached nobody.

use tauri::{AppHandle, Emitter};

use crate::floating;
use crate::settings_requests::SettingsRequests;
use crate::window::MAIN;

/// Event telling the main window that a section waits to be shown.
pub const SECTION_EVENT: &str = "settings:section";

/// Pages the interface knows: the list of the sections, then each of them.
pub const SECTIONS: &[&str] = &[
    "menu", "general", "tryVoice", "audio", "voice", "key", "usage",
];

/// Whether `section` is one the interface knows.
pub fn is_section(section: &str) -> bool {
    SECTIONS.contains(&section)
}

/// Shows `section` in the main window, which replaces the bubble. Waits for
/// the main thread: call it from another one.
pub fn open(app: &AppHandle, requests: &SettingsRequests, section: &str) {
    requests.ask(section);
    floating::to_main(app);
    let _ = app.emit_to(MAIN, SECTION_EVENT, ());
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
