//! Per-application audio capture port (inbound direction).
//!
//! No call application is named in code: the user picks one from the list.

use std::fmt;

use crate::error::ErrorCode;
use crate::ports::notify::Notify;
use crate::ports::source::AudioSource;

/// Stable, opaque identifier of an application, kept across its restarts
/// (for example derived from the executable path by the adapter).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppId(String);

impl AppId {
    /// Wraps an adapter-defined identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The identifier as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An application currently producing audio.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AppAudioInfo {
    /// Stable identifier.
    pub id: AppId,
    /// Name shown to the user.
    pub display_name: String,
    /// Whether the system registers it as a web browser (found from the
    /// system's browser registrations, never from a list of names): all
    /// its tabs share one volume.
    pub is_browser: bool,
}

/// Lists applications producing audio and captures one of them.
pub trait AppAudioCatalog: Send + Sync {
    /// Whether per-application capture works on this system (probed, not
    /// inferred from the OS version).
    fn is_supported(&self) -> bool;

    /// Applications producing audio, grouped by application.
    fn list(&self) -> Result<Vec<AppAudioInfo>, ErrorCode>;

    /// Opens a capture of everything `app` plays. The adapter reattaches if
    /// the application restarts.
    fn open_capture(&self, app: &AppId) -> Result<Box<dyn AudioSource>, ErrorCode>;

    /// Registers the callback invoked when the list may have changed; by
    /// default the list is only read again with the devices.
    fn set_change_notify(&self, notify: Notify) {
        let _ = notify;
    }
}

/// No per-application capture on this system (or none wired): the list is
/// empty and every capture is refused with
/// [`ErrorCode::AppCaptureUnsupported`].
#[derive(Clone, Copy, Debug, Default)]
pub struct NoAppAudio;

impl AppAudioCatalog for NoAppAudio {
    fn is_supported(&self) -> bool {
        false
    }

    fn list(&self) -> Result<Vec<AppAudioInfo>, ErrorCode> {
        Err(ErrorCode::AppCaptureUnsupported)
    }

    fn open_capture(&self, _app: &AppId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        Err(ErrorCode::AppCaptureUnsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_app_audio_refuses_everything() {
        let apps = NoAppAudio;
        assert!(!apps.is_supported());
        assert_eq!(apps.list(), Err(ErrorCode::AppCaptureUnsupported));
        assert!(apps.open_capture(&AppId::new("x")).is_err());
        apps.set_change_notify(Notify::noop());
    }
}
