//! Voice separation port: two people speaking at once, told apart locally
//! before their speech is translated.

use std::fmt::Debug;
use std::time::Duration;

use crate::audio::block::AudioBlock;

/// Progress of a separator just opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SeparatorState {
    /// Loading its model: nothing may be pushed yet.
    Preparing,
    /// Separating what is pushed.
    Running,
    /// It stopped for good.
    Failed,
}

/// One separation in progress. The work runs on the adapter's own thread:
/// no call blocks.
pub trait VoiceSeparator: Send + Debug {
    /// Current state.
    fn state(&self) -> SeparatorState;

    /// Time between a block pushed and the moment its voices are expected
    /// at the latest, the computing time allowed included.
    fn delay(&self) -> Duration;

    /// Hands over the next 10 ms block heard.
    fn push(&mut self, block: &AudioBlock);

    /// Writes the two voices of the next block into `voices` if they are
    /// ready; returns whether they were. Blocks come out in the order they
    /// were pushed, one for one, and a voice keeps its place while it goes
    /// on speaking.
    fn take(&mut self, voices: &mut [AudioBlock; 2]) -> bool;
}

/// Opens separators.
pub trait VoiceSeparation: Send + Sync {
    /// Whether what separation needs is present on this computer. Asked on
    /// every engine tick: it must cost next to nothing.
    fn is_available(&self) -> bool;

    /// Starts a separator, returned at once while it prepares itself;
    /// `None` when separation is not available.
    fn open(&self) -> Option<Box<dyn VoiceSeparator>>;
}

/// No separation on this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoSeparation;

impl VoiceSeparation for NoSeparation {
    fn is_available(&self) -> bool {
        false
    }

    fn open(&self) -> Option<Box<dyn VoiceSeparator>> {
        None
    }
}
