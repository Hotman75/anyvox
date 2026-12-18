//! Sounds several people make in a call.

use std::time::Duration;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::signals;

/// `secs` of speech.
pub fn speech(secs: u64, seed: u64) -> Vec<f32> {
    signals::speech_like(INTERNAL_SAMPLE_RATE, Duration::from_secs(secs), seed)
}

/// `secs` of silence.
pub fn silence(secs: u64) -> Vec<f32> {
    signals::silence(INTERNAL_SAMPLE_RATE, Duration::from_secs(secs))
}
