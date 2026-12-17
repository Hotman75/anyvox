//! What telling two voices apart needs on this computer: its two files,
//! downloaded when the user asks, and Microsoft's Visual C++ libraries.
//! Without an address for the files, nothing is offered.

mod error;
pub mod service;
mod visual_cpp;

use std::io::Read;
use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_separation::LocalSeparation;
use anyvox_separation::install::{self, FileSource, InstallError};
use tauri::{AppHandle, Emitter, Manager};

use crate::dto::separation_setup::SeparationSetupDto;
use crate::shell::Shell;

pub use error::SeparationSetupError;
pub use service::{SeparationSetup, SetupStatus};

/// Name of the interface event carrying a [`SeparationSetupDto`] whenever it
/// changes.
pub const SEPARATION_SETUP_CHANNEL: &str = "separation:setup";

/// Manages the [`SeparationSetup`] of `separation`. Once its files are
/// there, the option the user asked for is turned on, without a restart.
pub fn start(app: &AppHandle, shell: &Shell, separation: LocalSeparation) {
    let files = separation.files().clone();
    let shell = shell.clone();
    let emitter = app.clone();
    app.manage(Arc::new(SeparationSetup::new(
        install::download_size(),
        visual_cpp::is_installed,
        move |watch| install::install(&files, &Published, watch),
        move || {
            separation.refresh();
            if shell.send(EngineCommand::SetSeparateVoices(true)).is_err() {
                log::info!("separation: ready, not turned on");
            }
        },
        move |status| {
            if emitter
                .emit(SEPARATION_SETUP_CHANNEL, SeparationSetupDto::from(status))
                .is_err()
            {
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
