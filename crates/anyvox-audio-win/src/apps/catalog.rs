//! [`AppAudioCatalog`] over WASAPI audio sessions and process loopback.

use std::fmt;
use std::sync::{Arc, Mutex};

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppAudioInfo, AppId};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::source::AudioSource;

use super::resolve::list_groups;
use super::session_watch::{AppNotifySlot, SessionWatcher};
use super::support;
use crate::app_capture::AppCapture;
use crate::com::on_mta_thread;

/// Lists the applications that have an audio session on any active
/// playback endpoint, grouped by executable, and captures one of them.
///
/// An application is identified by the path of its executable (lowercased),
/// so a choice is found again after the application restarts. Its name is
/// the one it gives its sessions, or else the executable's file name. Those
/// playing now come first. Anyvox itself and the system sounds are left out.
pub struct WasapiAppCatalog {
    notify: AppNotifySlot,
    _watcher: SessionWatcher,
}

impl WasapiAppCatalog {
    /// Connects to the audio service and starts watching sessions.
    pub fn new() -> Result<Self, ErrorCode> {
        let notify: AppNotifySlot = Arc::new(Mutex::new(Notify::noop()));
        let watcher = SessionWatcher::start(Arc::clone(&notify))?;
        Ok(Self {
            notify,
            _watcher: watcher,
        })
    }

    /// Registers the callback invoked when the list may have changed (a
    /// session created, started, stopped or expired; an endpoint added,
    /// removed or made default). Call [`AppAudioCatalog::list`] again then.
    pub fn set_change_notify(&self, notify: Notify) {
        if let Ok(mut slot) = self.notify.lock() {
            *slot = notify;
        }
    }

    /// Opens the capture of `app` with its own type, which also reports
    /// whether the application is attached and silent
    /// ([`AppCapture::status`]).
    pub fn open_app_capture(&self, app: &AppId) -> Result<AppCapture, ErrorCode> {
        if !support::is_supported() {
            return Err(ErrorCode::AppCaptureUnsupported);
        }
        AppCapture::open(app)
    }
}

impl AppAudioCatalog for WasapiAppCatalog {
    fn is_supported(&self) -> bool {
        support::is_supported()
    }

    fn list(&self) -> Result<Vec<AppAudioInfo>, ErrorCode> {
        on_mta_thread(|| Ok(list_groups()?.into_iter().map(|group| group.info).collect()))
    }

    fn open_capture(&self, app: &AppId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        Ok(Box::new(self.open_app_capture(app)?))
    }

    fn set_change_notify(&self, notify: Notify) {
        WasapiAppCatalog::set_change_notify(self, notify);
    }
}

impl fmt::Debug for WasapiAppCatalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WasapiAppCatalog").finish_non_exhaustive()
    }
}
