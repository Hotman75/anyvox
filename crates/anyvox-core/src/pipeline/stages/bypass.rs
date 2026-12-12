//! Stage that passes audio through unchanged.

use crate::audio::block::AudioBlock;
use crate::pipeline::stage::Stage;

/// Leaves blocks untouched (placeholder, or a stage switched off).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Bypass;

impl Stage for Bypass {
    fn process(&mut self, _block: &mut AudioBlock) {}
}
