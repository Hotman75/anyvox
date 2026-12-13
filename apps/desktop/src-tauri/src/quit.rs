//! "Quit" from the tray: exits at once, unless a "speak" recording waits
//! unsaved; then Windows asks first (a native dialog: the main window may
//! be closed), and "Keep it" leaves the application running.

use anyvox_core::api::recording::RecordingState;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::labels::TrayLabels;
use crate::shell::Shell;

/// Exits, or asks first while a recording waits.
pub fn request(app: &AppHandle, labels: &TrayLabels) {
    if !recording_waits(app) {
        app.exit(0);
        return;
    }
    let handle = app.clone();
    app.dialog()
        .message(&labels.quit_pending)
        .title(&labels.tooltip)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            labels.quit_anyway.clone(),
            labels.quit_keep.clone(),
        ))
        .show(move |quit| {
            if quit {
                log::info!("quit confirmed, unsaved recording dropped");
                handle.exit(0);
            }
        });
}

/// Whether the engine keeps a stopped recording not saved yet.
fn recording_waits(app: &AppHandle) -> bool {
    app.try_state::<Shell>()
        .is_some_and(|shell| shell.engine().snapshot().recording.state == RecordingState::Ready)
}
