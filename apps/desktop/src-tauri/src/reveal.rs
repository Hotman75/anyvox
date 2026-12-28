//! How a new window is shown: with the focus when the user asked for it,
//! or as the window it replaces was (a window rebuilt after its web view
//! failed must not steal the focus from a game or a call).
#![allow(unsafe_code)]

use tauri::WebviewWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, ShowWindow,
};

/// How a window is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reveal {
    /// Shown and given the focus.
    Focused,
    /// Shown; Windows may give it the focus.
    Shown,
    /// Shown without taking the focus.
    Unfocused,
    /// Minimised, without taking the focus.
    Minimized,
    /// Left hidden.
    Hidden,
}

impl Reveal {
    /// How `window` is shown now, so that a window replacing it is shown
    /// the same way.
    pub fn of(window: &WebviewWindow) -> Self {
        Self::from_state(
            window.is_visible().unwrap_or(true),
            window.is_minimized().unwrap_or(false),
            is_in_front(window),
        )
    }

    /// The way of showing a window that is `visible`, `minimized` and
    /// `focused`.
    pub fn from_state(visible: bool, minimized: bool, focused: bool) -> Self {
        if !visible {
            Self::Hidden
        } else if minimized {
            Self::Minimized
        } else if focused {
            Self::Focused
        } else {
            Self::Unfocused
        }
    }
}

/// Whether the user is working in `window`. Asked of Windows: the keyboard
/// focus itself belongs to the web view inside it.
pub fn is_in_front(window: &WebviewWindow) -> bool {
    // SAFETY: only reads which window is in front.
    let front = unsafe { GetForegroundWindow() };
    window
        .hwnd()
        .is_ok_and(|handle| !front.is_invalid() && handle == front)
}

/// Shows the new, still hidden `window` as `reveal` says.
pub fn show(window: &WebviewWindow, reveal: Reveal) {
    match reveal {
        Reveal::Focused => {
            let _ = window.show();
            let _ = window.set_focus();
        }
        Reveal::Shown => {
            let _ = window.show();
        }
        Reveal::Unfocused => show_inactive(window, false),
        Reveal::Minimized => show_inactive(window, true),
        Reveal::Hidden => {}
    }
}

/// Shows `window` without activating it, minimised or not. Through Windows
/// itself: Tauri's `show` activates the window.
fn show_inactive(window: &WebviewWindow, minimized: bool) {
    let command = if minimized {
        SW_SHOWMINNOACTIVE
    } else {
        SW_SHOWNOACTIVATE
    };
    if let Ok(handle) = window.hwnd() {
        // SAFETY: only changes how the window is shown; a handle no longer
        // valid is refused by Windows.
        let _ = unsafe { ShowWindow(handle, command) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_replaced_window_state_is_kept() {
        assert_eq!(Reveal::from_state(false, true, true), Reveal::Hidden);
        assert_eq!(Reveal::from_state(true, true, true), Reveal::Minimized);
        assert_eq!(Reveal::from_state(true, false, true), Reveal::Focused);
        assert_eq!(Reveal::from_state(true, false, false), Reveal::Unfocused);
    }
}
