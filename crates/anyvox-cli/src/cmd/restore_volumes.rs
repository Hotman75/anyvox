//! `restore-volumes`: sets the applications a killed `listen` left lowered
//! back to their own level, from the journal folder given to `listen
//! --journal`. Fails if a level is still to set back (the application has
//! no audio session now): run it again while the application plays.
//!
//! ```text
//! anyvox-cli restore-volumes --journal <folder>
//! ```

use std::path::Path;

use anyvox_audio_win::WasapiAppVolume;

use crate::cmd::CommandError;
use crate::console;
use crate::volume_journal::{VolumeJournal, recover};

/// Restores what the journal in `dir` holds.
pub fn run(dir: &Path) -> Result<(), CommandError> {
    let journal = VolumeJournal::open(Some(dir));
    let recovered = recover(&WasapiAppVolume::new()?, &journal)?;
    console::out(format_args!(
        "restored {}, left {}",
        recovered.restored, recovered.left
    ));
    if recovered.left > 0 {
        return Err(
            "some applications have no audio session: their level is still to set back".into(),
        );
    }
    Ok(())
}
