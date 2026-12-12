//! Ordered chain of stages.

use std::fmt;

use super::stage::Stage;
use crate::audio::block::AudioBlock;

/// Stages applied one after the other. Built once when a direction starts;
/// processing never allocates. An empty chain leaves blocks untouched.
#[derive(Default)]
pub struct Chain {
    stages: Vec<Box<dyn Stage>>,
}

impl Chain {
    /// An empty chain.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `stage` at the end (setup only, never on the audio path).
    pub fn push(&mut self, stage: Box<dyn Stage>) {
        self.stages.push(stage);
    }

    /// Appends `stage` and returns the chain, for building in one expression.
    pub fn with(mut self, stage: Box<dyn Stage>) -> Self {
        self.push(stage);
        self
    }

    /// Applies every stage, in order, to `block`.
    pub fn process(&mut self, block: &mut AudioBlock) {
        for stage in &mut self.stages {
            stage.process(block);
        }
    }

    /// Resets every stage.
    pub fn reset(&mut self) {
        self.stages.iter_mut().for_each(|stage| stage.reset());
    }

    /// Number of stages.
    pub fn len(&self) -> usize {
        self.stages.len()
    }

    /// Whether the chain has no stage.
    pub fn is_empty(&self) -> bool {
        self.stages.is_empty()
    }
}

impl fmt::Debug for Chain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Chain")
            .field("stages", &self.stages.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::stages::bypass::Bypass;
    use crate::pipeline::stages::gain::Gain;

    #[test]
    fn applies_stages_in_order() {
        let mut chain = Chain::new()
            .with(Box::new(Gain::new(0.5)))
            .with(Box::new(Bypass))
            .with(Box::new(Gain::new(0.5)));
        assert_eq!(chain.len(), 3);
        let mut block = AudioBlock::from_array([0.8; crate::audio::format::BLOCK_SAMPLES]);
        chain.process(&mut block);
        assert!(block.samples().iter().all(|s| *s == 0.2));
    }

    #[test]
    fn empty_chain_is_exact() {
        let mut chain = Chain::new();
        let mut block = AudioBlock::from_array(std::array::from_fn(|i| (i as f32).sin()));
        let copy = block;
        chain.process(&mut block);
        assert_eq!(block, copy);
        assert!(chain.is_empty());
    }
}
