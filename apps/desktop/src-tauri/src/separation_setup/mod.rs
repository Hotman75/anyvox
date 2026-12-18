//! What giving each person heard a voice of their own needs on this
//! computer: its files, downloaded when the user asks, and Microsoft's
//! Visual C++ libraries. Without an address for its files, the option is not
//! offered.

mod error;
pub mod service;
mod visual_cpp;

use std::io::Read;
use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_separation::LocalVoicePrints;
use anyvox_separation::install::{self, FileSource, InstallError};
use tauri::{AppHandle, Emitter, Manager};

use crate::dto::separation_setup::SeparationSetupDto;
use crate::shell::Shell;

pub use error::SeparationSetupError;
pub use service::{SeparationSetup, SetupStatus};

/// Name of the interface event carrying a [`SeparationSetupDto`] whenever it
/// changes.
pub const SEPARATION_SETUP_CHANNEL: &str = "separation:setup";

/// Manages the [`SeparationSetup`], shared. Once the files are there, the
/// option is turned on, without a restart.
pub fn start(app: &AppHandle, shell: &Shell, voice_prints: LocalVoicePrints) {
    let files = voice_prints.files().clone();
    let weighed = files.clone();
    let (shell, emitter) = (shell.clone(), app.clone());
    app.manage(Arc::new(SeparationSetup::new(
        move || install::download_size(&weighed),
        visual_cpp::is_installed,
        move |watch| install::install(&files, &Published, watch),
        move || {
            // The engine sees the files before it is asked to use them.
            voice_prints.refresh();
            if shell.send(EngineCommand::SetVoicePerPerson(true)).is_err() {
                log::info!("separation: ready, not turned on");
            }
        },
        move |status| {
            let status = SeparationSetupDto::from(status);
            if emitter.emit(SEPARATION_SETUP_CHANNEL, status).is_err() {
                log::debug!("separation setup not delivered");
            }
        },
    )));
}

/// The files, where they are published.
struct Published;

impl FileSource for Published {
    fn open(&self, url: &str, max_bytes: u64) -> Result<Box<dyn Read + Send>, InstallError> {
        anyvox_gemini::open_file(url, max_bytes).map_err(|_| InstallError::Unreachable)
    }
}
