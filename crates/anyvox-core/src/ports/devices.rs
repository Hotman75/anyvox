//! Audio device catalog port.

use std::fmt;

use crate::error::ErrorCode;
use crate::ports::notify::Notify;
use crate::ports::sink::AudioSink;
use crate::ports::source::AudioSource;

/// Stable, opaque identifier of an audio endpoint, kept across restarts.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeviceId(String);

impl DeviceId {
    /// Wraps an adapter-defined identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The identifier as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for DeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whether an endpoint records or plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceFlow {
    /// Recording endpoint (microphone, cable output).
    Capture,
    /// Playback endpoint (headphones, cable input).
    Render,
}

/// Physical device, virtual cable or endpoint made by another program.
/// Anything but the virtual cable may be a microphone or be listened to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DeviceKind {
    /// Hardware endpoint.
    Physical,
    /// Virtual audio cable endpoint.
    Virtual,
    /// Endpoint made by another program (the surround sound of a headset's
    /// software, noise removal, a mixer): a legitimate device.
    Software,
}

/// Description of one endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeviceInfo {
    /// Stable identifier.
    pub id: DeviceId,
    /// Name shown by the system.
    pub name: String,
    /// Recording or playback.
    pub flow: DeviceFlow,
    /// Hardware, virtual cable or made by another program.
    pub kind: DeviceKind,
    /// Whether it is the system default for its flow.
    pub is_default: bool,
}

/// Lists audio endpoints and opens streams on them.
pub trait DeviceCatalog: Send + Sync {
    /// Active endpoints of the given flow.
    fn list(&self, flow: DeviceFlow) -> Result<Vec<DeviceInfo>, ErrorCode>;

    /// System default endpoint of the given flow, if any.
    fn default_device(&self, flow: DeviceFlow) -> Result<Option<DeviceId>, ErrorCode>;

    /// Opens a capture stream on `id`.
    fn open_capture(&self, id: &DeviceId) -> Result<Box<dyn AudioSource>, ErrorCode>;

    /// Opens a playback stream on `id`.
    fn open_render(&self, id: &DeviceId) -> Result<Box<dyn AudioSink>, ErrorCode>;

    /// Registers the callback invoked when endpoints or defaults change.
    fn set_change_notify(&self, notify: Notify);
}
