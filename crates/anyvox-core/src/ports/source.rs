//! Audio source port (microphone, call application, file).

use crate::ports::notify::Notify;
use crate::ports::stream_health::StreamHealth;

/// Producer of mono `f32` samples at 48 kHz.
///
/// The adapter converts format and channels at the edge and buffers captured
/// audio; the core pulls it on its own 10 ms cadence.
pub trait AudioSource: Send {
    /// Copies up to `out.len()` buffered samples into `out` and returns how
    /// many were written. Never blocks; returns 0 when nothing is buffered.
    fn read(&mut self, out: &mut [f32]) -> usize;

    /// Number of samples ready to be read.
    fn available(&self) -> usize;

    /// Registers the callback invoked when new samples are buffered.
    fn set_notify(&mut self, notify: Notify);

    /// Current health of the stream.
    fn health(&self) -> StreamHealth;
}
