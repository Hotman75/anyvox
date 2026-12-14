//! Floating mode: the bubble and the main window take turns, one replaces
//! the other. The engine keeps running whichever is shown.

use tauri::{AppHandle, Manager};

use crate::bubble_window;
use crate::main_placement;
use crate::window::{self, MAIN};

/// Shows the bubble, then destroys the main window (kept if the bubble
/// could not be built, so the user is never left without a window).
pub fn to_bubble(app: &AppHandle) {
    if !bubble_window::open(app) {
        return;
    }
    if let Some(main) = app.get_webview_window(MAIN) {
        // Reopened exactly there when coming back.
        main_placement::remember(&main);
        let _ = main.destroy();
    }
}

/// Shows the main window, then closes the bubble. Also used by the tray
/// and by a second launch.
pub fn to_main(app: &AppHandle) {
    window::open(app);
    if app.get_webview_window(MAIN).is_some() {
        bubble_window::close(app);
    }
}
