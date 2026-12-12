//! Native dialog shown when Anyvox cannot start: no window exists yet, and
//! the tray icon may not either, so a failed start would otherwise be silent.

#![allow(unsafe_code)]

use std::path::Path;

use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::HSTRING;

use crate::labels;

/// Tells the user Anyvox could not start and where its logs are. Blocks
/// until the dialog is closed. Shows no error text: only the log folder.
pub fn show(log_folder: &Path) {
    let labels = labels::startup_failure_labels(&log_folder.display().to_string());
    let message = HSTRING::from(labels.message);
    let title = HSTRING::from(labels.title);
    // SAFETY: both strings are valid, null-terminated UTF-16 kept alive for
    // the call; no owner window.
    unsafe {
        MessageBoxW(None, &message, &title, MB_OK | MB_ICONERROR);
    }
}
