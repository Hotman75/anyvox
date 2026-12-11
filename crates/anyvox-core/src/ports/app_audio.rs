//! Per-application audio capture port (inbound direction).
//!
//! No call application is named in code: the user picks one from the list.

use std::fmt;

use crate::error::ErrorCode;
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
}
