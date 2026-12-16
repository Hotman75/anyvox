//! Updates of the application: looked for at start then once a day (unless
//! the user turned it off), offered to the interface, and installed only
//! when the user asks. Everything goes through Rust: no window is granted
//! the updater plugin.

mod error;
pub mod guard;
pub mod plugin_source;
pub mod schedule;
pub mod service;
pub mod source;

use std::io;
use std::sync::Arc;

use tauri::utils::config::BundleType;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter, Manager};

use crate::cable_setup::CableSetup;
use crate::dto::update::UpdateStatusDto;
use crate::shell::Shell;

pub use error::UpdateError;
pub use service::{UpdateService, UpdateStage, UpdateStatus};

use plugin_source::PluginSource;

/// Name of the interface event carrying an [`UpdateStatusDto`] whenever it
/// changes.
pub const UPDATE_CHANNEL: &str = "updates:status";

/// Manages the [`UpdateService`] and starts looking for updates.
/// `shut_down` stops the engine before the installer replaces the files.
pub fn start(app: &AppHandle, shell: &Shell, shut_down: fn(&AppHandle)) -> io::Result<()> {
    // Only what the installer put there can be replaced by it: an executable
    // run from elsewhere would leave itself untouched and install a second one.
    let supported = bundle_type() == Some(BundleType::Nsis);
    let handle = app.clone();
    let source = PluginSource::new(app.clone(), move || shut_down(&handle));
    let engine = shell.engine().clone();
    let cable = app
        .try_state::<Arc<CableSetup>>()
        .map(|setup| Arc::clone(&setup));
    let emitter = app.clone();
    let held = shell.clone();
    let service = Arc::new(UpdateService::new(
        supported,
        source,
        move || {
            guard::is_blocked(&engine.snapshot())
                || cable.as_ref().is_some_and(|setup| setup.is_running())
        },
        move |status| {
            held.set_installing(status.stage == UpdateStage::Installing);
            if emitter
                .emit(UPDATE_CHANNEL, UpdateStatusDto::from(status))
                .is_err()
            {
                log::debug!("update status not delivered");
            }
        },
    ));
    app.manage(Arc::clone(&service));
    if !supported {
        log::info!("updates: not put there by the installer, never looked for");
        return Ok(());
    }
    let engine = shell.engine().clone();
    schedule::spawn(service, move || engine.snapshot().settings.check_updates)
}
