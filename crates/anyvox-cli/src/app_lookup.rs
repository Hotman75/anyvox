//! Waits for an application to have an audio session, for the commands
//! that capture a real application started just before them.

use std::thread;
use std::time::{Duration, Instant};

use anyvox_core::ports::app_audio::{AppAudioCatalog, AppAudioInfo};

use crate::cmd::CommandError;
use crate::cmd::capture_app::find_app;

/// Longest wait for the application to show an audio session.
pub const APP_WAIT: Duration = Duration::from_secs(15);

/// Wait between two looks at the applications.
const LOOK_STEP: Duration = Duration::from_millis(200);

/// The application asked for (identifier or name, see [`find_app`]), once
/// it has an audio session; an error after `limit`.
pub fn wait_for_app(
    catalog: &dyn AppAudioCatalog,
    query: &str,
    limit: Duration,
) -> Result<AppAudioInfo, CommandError> {
    if !catalog.is_supported() {
        return Err("per-application capture is not available on this system".into());
    }
    let until = Instant::now() + limit;
    loop {
        let apps = catalog.list()?;
        match find_app(&apps, query) {
            Ok(app) => return Ok(app.clone()),
            Err(error) if Instant::now() >= until => return Err(error.into()),
            Err(_) => thread::sleep(LOOK_STEP),
        }
    }
}
