//! Gain stage.

use crate::audio::block::AudioBlock;
use crate::audio::fade::{DEFAULT_FADE, Ramp};
use crate::config::volume::Volume;
use crate::pipeline::stage::Stage;

/// Multiplies blocks by a linear gain. Gain changes are faded over
/// [`DEFAULT_FADE`] so they never click; unity gain is bit-exact.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gain {
    ramp: Ramp,
}

impl Gain {
    /// A stage at linear gain `gain`.
    pub fn new(gain: f32) -> Self {
        Self {
            ramp: Ramp::with_duration(gain, DEFAULT_FADE),
        }
    }

    /// A stage at the gain of `volume`.
    pub fn from_volume(volume: Volume) -> Self {
        Self::new(volume.gain())
    }

    /// Fades to linear gain `gain`.
    pub fn set_gain(&mut self, gain: f32) {
        self.ramp.set_target(gain);
    }

    /// Gain being faded to (or held).
    pub fn gain(&self) -> f32 {
        self.ramp.target()
    }
}

impl Stage for Gain {
    fn process(&mut self, block: &mut AudioBlock) {
        self.ramp.apply(block.samples_mut());
    }

    fn reset(&mut self) {
        self.ramp.jump_to(self.ramp.target());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::BLOCK_SAMPLES;

    #[test]
    fn fades_to_new_gain() {
        let mut gain = Gain::from_volume(Volume::MAX);
        gain.set_gain(0.0);
        let mut block = AudioBlock::from_array([1.0; BLOCK_SAMPLES]);
        gain.process(&mut block);
        let s = block.samples();
        assert!(s.windows(2).all(|w| w[1] <= w[0]));
        assert!(s[0] > 0.99);
        // 20 ms fade: half-way after one 10 ms block.
        assert!((s[BLOCK_SAMPLES - 1] - 0.5).abs() < 0.01);
        let mut block = AudioBlock::from_array([1.0; BLOCK_SAMPLES]);
        gain.process(&mut block);
        assert_eq!(block.samples()[BLOCK_SAMPLES - 1], 0.0);
    }
}
