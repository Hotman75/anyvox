//! Port speaking a short sentence with a prebuilt voice, to let the user
//! hear it before choosing it.

use crate::config::voices::VoiceName;
use crate::error::ErrorCode;

/// Speaks with a prebuilt voice, outside any translation session.
///
/// The call goes over the network, uses the stored API key and consumes
/// part of its quota. It blocks: never call it from an audio thread.
pub trait VoicePreview: Send + Sync {
    /// `text` said by `voice`: mono samples at
    /// [`DOWNLINK_SAMPLE_RATE`](crate::audio::format::DOWNLINK_SAMPLE_RATE).
    ///
    /// A voice the service refuses yields [`ErrorCode::VoiceUnknown`].
    fn speak(&self, voice: &VoiceName, text: &str) -> Result<Vec<i16>, ErrorCode>;
}
