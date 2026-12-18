//! What giving the people heard voices of their own needs on this computer:
//! the files of each option, downloaded when the user asks, and Microsoft's
//! Visual C++ libraries. Without an address for its files, an option is not
//! offered.

mod error;
mod option;
pub mod service;
mod setups;
mod visual_cpp;

use std::io::Read;

use anyvox_separation::files::SeparationFiles;
use anyvox_separation::install::{self, FileSource, InstallError};
use anyvox_separation::{LocalSeparation, LocalVoicePrints};
use tauri::{AppHandle, Emitter, Manager};

use crate::dto::separation_setup::SeparationSetupDto;
use crate::shell::Shell;

pub use error::SeparationSetupError;
pub use option::VoiceOption;
pub use service::{SeparationSetup, SetupStatus};
pub use setups::VoiceSetups;

/// Name of the interface event carrying a [`SeparationSetupDto`] whenever it
/// changes.
pub const SEPARATION_SETUP_CHANNEL: &str = "separation:setup";

/// Manages the [`VoiceSetups`] of both options. Once its files are there,
/// the option the user asked for is turned on, without a restart.
pub fn start(
    app: &AppHandle,
    shell: &Shell,
    separation: LocalSeparation,
    voice_prints: LocalVoicePrints,
) {
    let separation_files = separation.files().clone();
    let prints_files = voice_prints.files().clone();
    app.manage(VoiceSetups::new(
        setup(
            app,
            shell,
            VoiceOption::SeparateVoices,
            separation_files,
            move || separation.refresh(),
        ),
        setup(
            app,
            shell,
            VoiceOption::VoicePerPerson,
            prints_files,
            move || voice_prints.refresh(),
        ),
    ));
}

/// The download of `option`'s `files`; `refresh` makes the engine see them.
fn setup(
    app: &AppHandle,
    shell: &Shell,
    option: VoiceOption,
    files: SeparationFiles,
    refresh: impl Fn() + Send + Sync + 'static,
) -> SeparationSetup {
    let (shell, ready, emitter) = (shell.clone(), app.clone(), app.clone());
    let weighed = files.clone();
    SeparationSetup::new(
        move || install::download_size(&weighed),
        visual_cpp::is_installed,
        move |watch| install::install(&files, &Published, watch),
        move || {
            refresh();
            let Some(setups) = ready.try_state::<VoiceSetups>() else {
                return;
            };
            if !setups.of(option).is_wanted() || shell.send(option.turn_on()).is_err() {
                log::info!("separation: ready, not turned on");
            }
            // It shares a file: the other option has less to download.
            setups.of(option.other()).weigh();
        },
        move |status| {
            if emitter
                .emit(
                    SEPARATION_SETUP_CHANNEL,
                    SeparationSetupDto::new(option, status),
                )
                .is_err()
            {
                log::debug!("separation setup not delivered");
            }
        },
    )
}

/// The files, where they are published.
struct Published;

impl FileSource for Published {
    fn open(&self, url: &str, max_bytes: u64) -> Result<Box<dyn Read + Send>, InstallError> {
        anyvox_gemini::open_file(url, max_bytes).map_err(|_| InstallError::Unreachable)
    }
}
