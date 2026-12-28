//! Keeping a window above the others, or releasing it, through Windows
//! itself. Tauri's own call rewrites the whole window style from what it
//! remembers: it would hide a window that [`crate::reveal`] showed without
//! the focus, which Tauri still believes hidden.
#![allow(unsafe_code)]

use tauri::WebviewWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SetWindowPos, WS_EX_TOPMOST,
};

/// Keeps `window` above the others, or releases it. Neither shows, moves
/// nor activates it; does nothing when it is already so.
pub fn set(window: &WebviewWindow, topmost: bool) {
    let Ok(handle) = window.hwnd() else {
        return;
    };
    // SAFETY: only reads the window's style; a handle no longer valid gives 0.
    let style = unsafe { GetWindowLongPtrW(handle, GWL_EXSTYLE) };
    if is_topmost(style) == topmost {
        return;
    }
    let after = if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: only changes the window's place in the stack; a handle no
    // longer valid is refused by Windows.
    if let Err(error) = unsafe { SetWindowPos(handle, Some(after), 0, 0, 0, 0, flags) } {
        log::warn!("window not pinned or released: {error}");
    }
}

fn is_topmost(ex_style: isize) -> bool {
    ex_style & (WS_EX_TOPMOST.0 as isize) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_style_windows_gives() {
        assert!(!is_topmost(0));
        assert!(is_topmost(0x0008));
        assert!(is_topmost(0x0808_0008));
        assert!(!is_topmost(0x0808_0080));
    }
}
