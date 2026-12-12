//! Processing stage trait (one 10 ms block, no allocation).

use crate::audio::block::AudioBlock;

/// One step of a processing chain, applied in place to a 10 ms block.
///
/// Called on the processing thread: implementations never allocate, lock,
/// block or log. Adding a voice effect means adding one stage in
/// `stages/` and one line where the chain is built.
pub trait Stage: Send {
    /// Processes `block` in place.
    fn process(&mut self, block: &mut AudioBlock);

    /// Forgets any internal state (filters, envelopes), as if freshly built.
    fn reset(&mut self) {}
}
