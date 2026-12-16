//! "Quit" from the tray: exits at once, unless a "speak" recording runs,
//! waits unsaved or is being saved, or VB-Audio's setup program for the
//! virtual cable is open; then Windows asks first (a native
//! dialog: the main window may be closed), and "Keep it" leaves the
//! application running. One question at a time. Ignored while an update is
//! being installed: the application is already stopping, and exiting before
//! the installer starts would drop the update and what is being saved.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyvox_core::api::recording::RecordingState;
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use crate::cable_setup::CableSetup;
use crate::labels;
use crate::shell::Shell;

/// Whether a question is already on screen.
static ASKING: AtomicBool = AtomicBool::new(false);

/// What quitting would lose or cut.
enum Stake {
    Recording,
    Saving,
    Pending,
    /// The cable's package is only kept safe, then deleted, by Anyvox.
    Cable,
}

/// Exits, or asks first while something is at stake, in the language the
/// interface has at that moment.
pub fn request(app: &AppHandle) {
    if is_updating(app) {
        return;
    }
    let Some(stake) = stake(app) else {
        app.exit(0);
        return;
    };
    ask(app, stake);
}

fn ask(app: &AppHandle, stake: Stake) {
    if ASKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let language = app
        .try_state::<Shell>()
        .and_then(|shell| shell.engine().snapshot().settings.ui_language);
    let labels = labels::tray_labels(language.as_ref().map(|code| code.as_str()));
    let message = match stake {
        Stake::Recording => &labels.quit_recording,
        Stake::Saving => &labels.quit_saving,
        Stake::Pending => &labels.quit_pending,
        Stake::Cable => &labels.quit_cable,
    };
    let (anyway, keep) = match stake {
        Stake::Cable => (&labels.quit_cable_anyway, &labels.quit_cable_keep),
        _ => (&labels.quit_anyway, &labels.quit_keep),
    };
    let cable_told = matches!(stake, Stake::Cable);
    let handle = app.clone();
    app.dialog()
        .message(message)
        .title(&labels.tooltip)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            anyway.clone(),
            keep.clone(),
        ))
        .show(move |quit| {
            ASKING.store(false, Ordering::Release);
            // An update may have started since the question was asked.
            if !quit || is_updating(&handle) {
                return;
            }
            // The question was about a recording: the answer does not cover
            // the cable being installed.
            if !cable_told && is_installing_cable(&handle) {
                ask(&handle, Stake::Cable);
                return;
            }
            log::info!("quit confirmed");
            handle.exit(0);
        });
}

/// Whether an update is being installed, which quitting would drop.
fn is_updating(app: &AppHandle) -> bool {
    let updating = app
        .try_state::<Shell>()
        .is_some_and(|shell| shell.is_installing());
    if updating {
        log::info!("quit ignored: an update is being installed");
    }
    updating
}

/// What a quit would lose now, if anything.
fn stake(app: &AppHandle) -> Option<Stake> {
    recording_stake(app).or_else(|| is_installing_cable(app).then_some(Stake::Cable))
}

fn is_installing_cable(app: &AppHandle) -> bool {
    app.try_state::<Arc<CableSetup>>()
        .is_some_and(|setup| setup.is_running())
}

fn recording_stake(app: &AppHandle) -> Option<Stake> {
    let recording = app.try_state::<Shell>()?.engine().snapshot().recording;
    if recording.saving {
        Some(Stake::Saving)
    } else {
        match recording.state {
            RecordingState::Recording => Some(Stake::Recording),
            RecordingState::Ready => Some(Stake::Pending),
            _ => None,
        }
    }
}
