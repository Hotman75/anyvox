//! `apps`: lists the applications that have an audio session.

use anyvox_audio_win::WasapiAppCatalog;
use anyvox_core::ports::app_audio::AppAudioCatalog;

use crate::cmd::CommandError;
use crate::console;

/// Prints whether per-application capture works, then each application
/// with its stable identifier.
pub fn run() -> Result<(), CommandError> {
    let catalog = WasapiAppCatalog::new()?;
    let support = if catalog.is_supported() {
        "available"
    } else {
        "not available on this system"
    };
    console::out(format_args!("Per-application capture: {support}"));
    let apps = catalog.list()?;
    if apps.is_empty() {
        console::out(format_args!("No application has an audio session."));
        return Ok(());
    }
    console::out(format_args!("Applications:"));
    for app in apps {
        console::out(format_args!("  {}  ({})", app.display_name, app.id));
    }
    Ok(())
}
