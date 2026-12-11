//! Audio sink port (virtual microphone, headphones, file).

use crate::ports::stream_health::StreamHealth;

/// How much audio a sink holds, in samples at 48 kHz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SinkFill {
    /// Samples queued and not yet played.
    pub queued: usize,
    /// Maximum samples the sink can hold.
    pub capacity: usize,
}

/// Consumer of mono `f32` samples at 48 kHz.
///
/// The adapter plays from its own buffer and plays silence (counted in
/// [`StreamHealth::glitched_samples`]) when that buffer runs dry.
pub trait AudioSink: Send {
    /// Queues as many samples from `samples` as fit and returns how many were
    /// accepted. Never blocks.
    fn write(&mut self, samples: &[f32]) -> usize;

    /// Current fill level.
    fn fill(&self) -> SinkFill;

    /// Current health of the stream.
    fn health(&self) -> StreamHealth;
}
