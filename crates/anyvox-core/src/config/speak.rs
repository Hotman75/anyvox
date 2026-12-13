//! "Speak" mode: the user's voice translated for an audience in the room
//! (a device) or kept in memory until saved as a file.

use crate::ports::devices::DeviceId;

/// Where the "speak" mode's translation goes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SpeakOutput {
    /// Played on a playback device; `None` follows the system default
    /// (never the virtual cable).
    Device(Option<DeviceId>),
    /// Kept in memory, then saved as a file chosen once translation stops.
    File,
}

impl Default for SpeakOutput {
    fn default() -> Self {
        Self::Device(None)
    }
}

/// How the "speak" mode's translation plays on a device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpeakPlayback {
    /// As it arrives.
    #[default]
    Continuous,
    /// Each sentence once it is over, as "try my voice" does.
    BySentence,
}
