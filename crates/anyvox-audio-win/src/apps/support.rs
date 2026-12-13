//! Whether per-application capture works here, found by trying it rather
//! than from the Windows version: a process loopback client is opened on
//! Anyvox's own process, initialised, then dropped without starting.

use std::sync::atomic::{AtomicBool, Ordering};

use wasapi::{AudioClient, Direction, StreamMode};

use crate::app_capture::{APP_CHANNELS, ENGINE_BUFFER_HNS};
use crate::com::on_mta_thread;
use crate::format::stream_format;

/// Set once the probe has succeeded: support does not go away while the
/// program runs. A failure is not kept, as it may be transient (audio
/// service restarting).
static SUPPORTED: AtomicBool = AtomicBool::new(false);

/// Whether a per-application capture can be opened on this system.
pub(crate) fn is_supported() -> bool {
    if SUPPORTED.load(Ordering::Acquire) {
        return true;
    }
    let supported = on_mta_thread(|| Ok(probe())).unwrap_or(false);
    if supported {
        SUPPORTED.store(true, Ordering::Release);
    }
    supported
}

fn probe() -> bool {
    let Ok(mut client) = AudioClient::new_application_loopback_client(std::process::id(), true)
    else {
        return false;
    };
    let mode = StreamMode::EventsShared {
        autoconvert: true,
        buffer_duration_hns: ENGINE_BUFFER_HNS,
    };
    client
        .initialize_client(&stream_format(APP_CHANNELS), Direction::Capture, mode, None)
        .is_ok()
}
