//! The engine's blocks in (10 ms at 48 kHz), the two voices' blocks out, one
//! for one and aligned: the model's rate is changed both ways and the
//! filters' delay removed.

use std::collections::VecDeque;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, UPLINK_SAMPLE_RATE};
use anyvox_core::audio::resample::{Decimator, Interpolator};

use crate::model::{ModelError, TwoVoices};
use crate::stitch::{AHEAD, FADE, HOP, Stitcher};

/// Samples at 48 kHz for one at the model's rate.
const RATIO: usize = (INTERNAL_SAMPLE_RATE / UPLINK_SAMPLE_RATE) as usize;

/// Samples of silence coming out before the first one heard: the voices are
/// that far behind.
const LEAD: usize = (AHEAD + FADE) * RATIO;

/// Blocks between a block pushed and its voices, the computing time apart:
/// what must be heard after it, the filters' delay rounded up.
pub const DELAY_BLOCKS: usize = (HOP * RATIO + LEAD) / BLOCK_SAMPLES + 1;

/// A voice back to 48 kHz.
#[derive(Debug)]
struct Track {
    interpolator: Interpolator,
    samples: VecDeque<f32>,
    /// Samples still to drop before the first one heard.
    lead: usize,
}

impl Track {
    fn new(filters_delay: usize) -> Self {
        Self {
            interpolator: Interpolator::from_uplink(),
            samples: VecDeque::new(),
            lead: LEAD + filters_delay,
        }
    }

    fn extend(&mut self, voice: &[f32]) {
        let mut raised = vec![0.0; self.interpolator.output_len(voice.len())];
        self.interpolator.process(voice, &mut raised);
        let dropped = self.lead.min(raised.len());
        self.lead -= dropped;
        self.samples.extend(&raised[dropped..]);
    }

    fn next_block(&mut self) -> Option<AudioBlock> {
        if self.samples.len() < BLOCK_SAMPLES {
            return None;
        }
        let mut block = AudioBlock::silence();
        let next = self.samples.drain(..BLOCK_SAMPLES);
        for (to, from) in block.samples_mut().iter_mut().zip(next) {
            *to = from;
        }
        Some(block)
    }
}

/// Blocks through the model.
#[derive(Debug)]
pub struct BlockStream<M> {
    stitcher: Stitcher<M>,
    decimator: Decimator,
    /// Sound at the model's rate waiting for a whole step.
    pending: Vec<f32>,
    tracks: [Track; 2],
}

impl<M: TwoVoices> BlockStream<M> {
    /// Nothing heard yet.
    pub fn new(model: M) -> Self {
        let decimator = Decimator::uplink();
        // Both filters, less the two samples the decimator waits for before
        // its first output.
        let both = decimator.delay() + Interpolator::from_uplink().delay();
        let filters_delay = both.round() as usize - (RATIO - 1);
        Self {
            stitcher: Stitcher::new(model),
            decimator,
            pending: Vec::with_capacity(HOP + BLOCK_SAMPLES),
            tracks: [Track::new(filters_delay), Track::new(filters_delay)],
        }
    }

    /// Takes the next block heard; computes when a step is complete.
    pub fn push(&mut self, block: &AudioBlock) -> Result<(), ModelError> {
        let mut lowered = [0.0; BLOCK_SAMPLES / RATIO];
        let count = self.decimator.process(block.samples(), &mut lowered);
        self.pending.extend_from_slice(&lowered[..count]);
        if self.pending.len() < HOP {
            return Ok(());
        }
        let voices = self.stitcher.step(&self.pending[..HOP])?;
        for (track, voice) in self.tracks.iter_mut().zip(voices) {
            track.extend(voice);
        }
        self.pending.drain(..HOP);
        Ok(())
    }

    /// Voices of the next block, if they are ready.
    pub fn take(&mut self) -> Option<[AudioBlock; 2]> {
        let [first, second] = &mut self.tracks;
        Some([first.next_block()?, second.next_block()?])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives everything to the first voice.
    struct Whole;

    impl TwoVoices for Whole {
        fn separate(&mut self, heard: &[f32]) -> Result<[Vec<f32>; 2], ModelError> {
            Ok([heard.to_vec(), vec![0.0; heard.len()]])
        }
    }

    fn sound(n: usize) -> f32 {
        let t = n as f32 / 48_000.0;
        // Growing louder: a shift by a whole period would show.
        0.2 * t.min(1.0) * (std::f32::consts::TAU * 440.0 * t).sin()
    }

    #[test]
    fn each_block_comes_out_once_at_its_place_and_in_time() {
        let mut stream = BlockStream::new(Whole);
        let mut out = 0;
        for index in 0..300 {
            let block = std::array::from_fn(|n| sound(index * BLOCK_SAMPLES + n));
            stream.push(&AudioBlock::from_array(block)).unwrap();
            while let Some([first, second]) = stream.take() {
                for (n, sample) in first.samples().iter().enumerate() {
                    let expected = sound(out * BLOCK_SAMPLES + n);
                    assert!((sample - expected).abs() < 2e-3, "block {out}");
                }
                assert!(second.samples().iter().all(|s| s.abs() < 1e-3));
                out += 1;
            }
            assert!(out + DELAY_BLOCKS > index, "block {index}: {out} out");
        }
    }
}
