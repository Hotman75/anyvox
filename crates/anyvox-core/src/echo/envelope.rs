//! Envelope of recently played audio: the features of each 10 ms block
//! (level and brightness, see [`BlockFeatures`]), the last
//! [`ENVELOPE_BLOCKS`] kept in a fixed ring (no allocation).
//!
//! Each direction records what it plays out; the other direction compares
//! what it hears against it (see [`SelfEchoGuard`](super::self_echo::SelfEchoGuard)
//! and [`MicGate`](super::mic_gate::MicGate)).

/// Blocks kept: 2.88 s, covering the longest echo delay looked for (2 s)
/// plus the longest comparison window and a margin.
pub const ENVELOPE_BLOCKS: usize = 288;

use crate::echo::features::BlockFeatures;

/// Features of the last blocks played, newest last.
#[derive(Clone, Debug)]
pub struct EchoEnvelope {
    blocks: [BlockFeatures; ENVELOPE_BLOCKS],
    /// Index of the next level written.
    next: usize,
    /// Levels written so far, up to [`ENVELOPE_BLOCKS`].
    len: usize,
    /// Blocks written since the last one at or above the audible floor.
    since_audible: Option<usize>,
    audible_floor: f32,
}

impl EchoEnvelope {
    /// An empty envelope; levels at or above `audible_floor` (linear RMS)
    /// count as sound.
    pub fn new(audible_floor: f32) -> Self {
        Self {
            blocks: [BlockFeatures::default(); ENVELOPE_BLOCKS],
            next: 0,
            len: 0,
            since_audible: None,
            audible_floor,
        }
    }

    /// Records the level of one block played (no brightness: compared on
    /// level only).
    pub fn push(&mut self, level: f32) {
        self.push_features(BlockFeatures::level_only(level));
    }

    /// Records the features of one block played.
    pub fn push_features(&mut self, features: BlockFeatures) {
        let level = features.level;
        self.blocks[self.next] = features;
        self.next = (self.next + 1) % ENVELOPE_BLOCKS;
        self.len = (self.len + 1).min(ENVELOPE_BLOCKS);
        self.since_audible = if level >= self.audible_floor {
            Some(0)
        } else {
            self.since_audible.map(|n| n.saturating_add(1))
        };
    }

    /// Level of the block played `age` blocks ago (0: the latest); silence
    /// beyond what is kept.
    pub fn get(&self, age: usize) -> f32 {
        self.features(age).level
    }

    /// Features of the block played `age` blocks ago (0: the latest);
    /// silence beyond what is kept.
    pub fn features(&self, age: usize) -> BlockFeatures {
        if age >= self.len {
            return BlockFeatures::default();
        }
        let index = (self.next + ENVELOPE_BLOCKS - 1 - age) % ENVELOPE_BLOCKS;
        self.blocks[index]
    }

    /// Blocks recorded, up to [`ENVELOPE_BLOCKS`].
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing was recorded yet.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Blocks played since the last audible one (0: the latest was), or
    /// `None` if none was audible since the envelope was cleared.
    pub fn blocks_since_audible(&self) -> Option<usize> {
        self.since_audible
    }

    /// Whether a block within the last `blocks` was audible.
    pub fn audible_within(&self, blocks: usize) -> bool {
        self.since_audible.is_some_and(|n| n < blocks)
    }

    /// Forgets everything played.
    pub fn clear(&mut self) {
        self.blocks = [BlockFeatures::default(); ENVELOPE_BLOCKS];
        self.next = 0;
        self.len = 0;
        self.since_audible = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_latest_levels_in_order() {
        let mut envelope = EchoEnvelope::new(0.01);
        let pushed = ENVELOPE_BLOCKS + 44;
        for i in 0..pushed {
            envelope.push(i as f32);
        }
        assert_eq!(envelope.len(), ENVELOPE_BLOCKS);
        assert_eq!(envelope.get(0), (pushed - 1) as f32);
        assert_eq!(envelope.get(ENVELOPE_BLOCKS - 1), 44.0);
        assert_eq!(envelope.get(ENVELOPE_BLOCKS), 0.0);
    }

    #[test]
    fn counts_blocks_since_sound() {
        let mut envelope = EchoEnvelope::new(0.1);
        assert_eq!(envelope.blocks_since_audible(), None);
        envelope.push(0.5);
        envelope.push(0.0);
        envelope.push(0.05);
        assert_eq!(envelope.blocks_since_audible(), Some(2));
        assert!(envelope.audible_within(3));
        assert!(!envelope.audible_within(2));
        envelope.clear();
        assert!(envelope.is_empty());
        assert_eq!(envelope.blocks_since_audible(), None);
    }
}
