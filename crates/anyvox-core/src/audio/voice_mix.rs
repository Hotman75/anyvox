//! Plays a second voice over the first without ever saturating.

use crate::audio::block::AudioBlock;

/// Highest sample the mix may reach.
const CEILING: f32 = 0.98;

/// How much of the lowered gain comes back on each block (full level again
/// within half a second).
const RELEASE: f32 = 0.02;

/// Adds a voice to another one, both lowered together when their sum would
/// saturate.
#[derive(Clone, Debug)]
pub struct VoiceMix {
    gain: f32,
}

impl VoiceMix {
    /// A mix at full level.
    pub fn new() -> Self {
        Self { gain: 1.0 }
    }

    /// Adds `other`, if any, to `block`.
    pub fn apply(&mut self, block: &mut AudioBlock, other: Option<&AudioBlock>) {
        if let Some(other) = other {
            for (sample, more) in block.samples_mut().iter_mut().zip(other.samples()) {
                *sample += more;
            }
        } else if self.gain >= 1.0 {
            return;
        }
        let peak = block.samples().iter().fold(0.0_f32, |p, s| p.max(s.abs()));
        let wanted = if peak > CEILING { CEILING / peak } else { 1.0 };
        let from = self.gain;
        self.gain = wanted.min(from + RELEASE).min(1.0);
        if from >= 1.0 && self.gain >= 1.0 {
            return;
        }
        let count = block.samples().len() as f32;
        for (index, sample) in block.samples_mut().iter_mut().enumerate() {
            let gain = from + (self.gain - from) * (index as f32 + 1.0) / count;
            *sample = (*sample * gain).clamp(-CEILING, CEILING);
        }
    }
}

impl Default for VoiceMix {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::BLOCK_SAMPLES;

    fn flat(amplitude: f32) -> AudioBlock {
        AudioBlock::from_array([amplitude; BLOCK_SAMPLES])
    }

    #[test]
    fn one_voice_alone_is_left_untouched() {
        let mut block = flat(1.0);
        VoiceMix::new().apply(&mut block, None);
        assert_eq!(block, flat(1.0));
    }

    #[test]
    fn quiet_voices_are_simply_added() {
        let mut block = flat(0.25);
        VoiceMix::new().apply(&mut block, Some(&flat(0.5)));
        assert_eq!(block, flat(0.75));
    }

    #[test]
    fn loud_voices_never_saturate_and_the_level_comes_back() {
        let mut mix = VoiceMix::new();
        for _ in 0..10 {
            let mut block = flat(0.9);
            mix.apply(&mut block, Some(&flat(0.9)));
            assert!(block.samples().iter().all(|s| s.abs() <= CEILING));
        }
        for _ in 0..60 {
            mix.apply(&mut flat(0.5), None);
        }
        let mut block = flat(0.5);
        mix.apply(&mut block, None);
        assert_eq!(block, flat(0.5));
    }
}
