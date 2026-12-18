//! The engine's blocks in (10 ms at 48 kHz), a print out for each
//! [`PRINT_BLOCKS`] of them.

use std::collections::VecDeque;

use anyvox_core::audio::block::AudioBlock;
use anyvox_core::audio::format::BLOCK_SAMPLES;
use anyvox_core::audio::resample::Decimator;
use anyvox_core::ports::voice_print::{PRINT_BLOCKS, VoicePrint};

use crate::model::ModelError;
use crate::speakers::fbank::{BANDS, FilterBank, Frame};
use crate::speakers::pitch::pitch;
use crate::speakers::print_model::{FRAMES, PrintModel};

/// Blocks through the model.
#[derive(Debug)]
pub struct PrintStream<M> {
    model: M,
    decimator: Decimator,
    bank: FilterBank,
    /// The last [`FRAMES`] frames.
    frames: VecDeque<Frame>,
    /// Sound since the previous print.
    sound: Vec<f32>,
    blocks: usize,
}

impl<M: PrintModel> PrintStream<M> {
    /// Nothing heard yet.
    pub fn new(model: M) -> Self {
        Self {
            model,
            decimator: Decimator::uplink(),
            bank: FilterBank::new(),
            frames: VecDeque::with_capacity(FRAMES + 1),
            sound: Vec::new(),
            blocks: 0,
        }
    }

    /// Takes the next block heard; gives a print when its turn comes.
    pub fn push(&mut self, block: &AudioBlock) -> Result<Option<VoicePrint>, ModelError> {
        let mut lowered = [0.0; BLOCK_SAMPLES];
        let written = self.decimator.process(block.samples(), &mut lowered);
        let lowered = &lowered[..written];
        self.sound.extend_from_slice(lowered);
        let frames = &mut self.frames;
        self.bank.push(lowered, &mut |frame| {
            if frames.len() == FRAMES {
                frames.pop_front();
            }
            frames.push_back(frame);
        });
        self.blocks += 1;
        if self.blocks < PRINT_BLOCKS {
            return Ok(None);
        }
        self.blocks = 0;
        let mut values = self.model.print(&self.window())?;
        let norm = values.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for value in &mut values {
                *value /= norm;
            }
        }
        let power = self.sound.iter().map(|s| s * s).sum::<f32>() / self.sound.len().max(1) as f32;
        let print = VoicePrint {
            values,
            level: power.sqrt(),
            pitch: pitch(&self.sound),
        };
        self.sound.clear();
        Ok(Some(print))
    }

    /// The last frames, each band centred; at the start the first frame
    /// stands in for those before it.
    fn window(&self) -> Vec<Frame> {
        let first = self.frames.front().copied().unwrap_or([0.0; BANDS]);
        let missing = FRAMES - self.frames.len();
        let mut window = vec![first; missing];
        window.extend(&self.frames);
        centre(&mut window);
        window
    }
}

/// Removes from each band its mean over `window`.
fn centre(window: &mut [Frame]) {
    for band in 0..BANDS {
        let mean = window.iter().map(|frame| frame[band]).sum::<f32>() / window.len() as f32;
        for frame in window.iter_mut() {
            frame[band] -= mean;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gives back the first frame seen.
    struct First;

    impl PrintModel for First {
        fn print(&mut self, window: &[Frame]) -> Result<Vec<f32>, ModelError> {
            assert_eq!(window.len(), FRAMES);
            Ok(window[FRAMES - 1].to_vec())
        }
    }

    #[test]
    fn a_print_of_norm_1_for_each_25_blocks() {
        let mut stream = PrintStream::new(First);
        let mut prints = Vec::new();
        for index in 0..60 {
            let block = std::array::from_fn(|n| {
                let t = (index * BLOCK_SAMPLES + n) as f32 / 48_000.0;
                0.2 * (std::f32::consts::TAU * 150.0 * t).sin() * (1.0 + (9.0 * t).sin())
            });
            prints.extend(stream.push(&AudioBlock::from_array(block)).unwrap());
        }
        assert_eq!(prints.len(), 2);
        for print in prints {
            let norm: f32 = print.values.iter().map(|v| v * v).sum();
            assert!((norm - 1.0).abs() < 1e-3);
            assert!(print.level > 0.05);
            assert!((print.pitch.unwrap() - 150.0).abs() < 5.0);
        }
    }
}
