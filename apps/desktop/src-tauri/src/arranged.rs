//! Whether Windows arranges a window itself (Windows key and an arrow, or
//! dropped on an edge of the screen): its size is then neither the user's
//! nor Anyvox's to change.
#![allow(unsafe_code)]

use tauri::{Runtime, WebviewWindow};
use windows::Win32::UI::WindowsAndMessaging::IsWindowArranged;

/// `false` too when it cannot be known.
pub fn is_arranged<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    window.hwnd().is_ok_and(|handle| {
        // SAFETY: only reads the state of the window; a handle no longer
        // valid is answered `false`.
        unsafe { IsWindowArranged(handle) }.as_bool()
    })
}
