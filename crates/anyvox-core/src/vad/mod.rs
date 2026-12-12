//! Voice activity detection: detector trait.
//!
//! A detector looks at one 10 ms block at a time and says whether speech is
//! in progress, already smoothed (short gaps between syllables bridged).
//! The longer tail during which audio keeps being sent after speech
//! belongs to the uplink, not to the detector. Detectors are replaceable:
//! the energy detector is the default.

pub mod energy;
pub mod preroll;

use std::time::Duration;

use crate::audio::block::AudioBlock;

/// Decides, block by block, whether someone is speaking.
///
/// Called on the processing thread: implementations never allocate, lock,
/// block or log.
pub trait VoiceDetector: Send {
    /// Feeds the next block and returns whether speech is in progress.
    fn detect(&mut self, block: &AudioBlock) -> bool;

    /// Forgets everything learnt (noise floor included), as if freshly built.
    fn reset(&mut self);

    /// How long before the start of the block that reports speech the
    /// speech is estimated to have begun (detectors that confirm speech
    /// over several blocks report it late). Zero by default.
    fn onset_delay(&self) -> Duration {
        Duration::ZERO
    }
}

/// Change in speech activity reported by the uplink.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpeechChange {
    /// Speech began in this block.
    Started,
    /// Speech stopped in this block (the send tail starts now).
    Ended,
}
