//! Virtual microphone port (the cable that carries outbound audio to the call).

use crate::error::ErrorCode;
use crate::ports::devices::DeviceId;

/// Presence and wiring of the virtual microphone.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum VirtualMicStatus {
    /// No virtual cable is installed.
    Missing,
    /// The cable is installed.
    Ready {
        /// Playback end Anyvox writes to.
        render_device: DeviceId,
        /// Whether the cable's recording end became the system default
        /// microphone, which the interface reports as a warning.
        is_default_microphone: bool,
    },
}

/// Detects the virtual microphone.
pub trait VirtualMic: Send + Sync {
    /// Current status.
    fn status(&self) -> Result<VirtualMicStatus, ErrorCode>;
}
