//! A block of sound on its way to the person who said it.

use crate::audio::block::AudioBlock;
use crate::ports::clock::Timestamp;

/// A block heard, with the time it was captured.
#[derive(Clone, Debug, PartialEq)]
pub struct HeardBlock {
    /// When its capture began.
    pub start: Timestamp,
    /// Silence standing in for a source gone: not something heard.
    pub missing: bool,
    /// Its sound.
    pub block: AudioBlock,
}
