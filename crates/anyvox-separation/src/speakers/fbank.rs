//! Spectrum of a voice as the recognition model was taught it: 80 bands
//! every 10 ms, worked out as Kaldi does ("fbank", 25 ms frames, Povey
//! window, no added noise). Any difference there makes the model worse, so
//! nothing here is a matter of taste.

use std::collections::VecDeque;
use std::f32::consts::PI;

use crate::speakers::fft::{BINS, Fourier, SIZE};

/// Bands of a frame.
pub const BANDS: usize = 80;

/// Samples a second this works on.
const RATE: f32 = 16_000.0;
/// Samples of a frame (25 ms).
const FRAME: usize = 400;
/// Samples between two frames (10 ms).
const SHIFT: usize = 160;
const PRE_EMPHASIS: f32 = 0.97;
const LOWEST: f32 = 20.0;

/// The bands of one frame.
pub type Frame = [f32; BANDS];

/// Sound in, frames out.
#[derive(Clone, Debug)]
pub struct FilterBank {
    fourier: Fourier,
    window: Vec<f32>,
    /// For each band, its first frequency and the weight of each from there.
    bands: Vec<(usize, Vec<f32>)>,
    /// Sound not used up yet.
    sound: VecDeque<f32>,
}

impl FilterBank {
    /// Without any sound yet.
    pub fn new() -> Self {
        let window = (0..FRAME)
            .map(|n| (0.5 - 0.5 * (2.0 * PI * n as f32 / (FRAME - 1) as f32).cos()).powf(0.85))
            .collect();
        Self {
            fourier: Fourier::new(),
            window,
            bands: bands(),
            sound: VecDeque::new(),
        }
    }

    /// Adds `samples` at 16 kHz; each frame complete is given to `sink`.
    pub fn push(&mut self, samples: &[f32], sink: &mut dyn FnMut(Frame)) {
        self.sound.extend(samples);
        while self.sound.len() >= FRAME {
            sink(self.frame());
            self.sound.drain(..SHIFT);
        }
    }

    fn frame(&self) -> Frame {
        let mut frame = [0.0; SIZE];
        for (into, from) in frame.iter_mut().zip(self.sound.iter().take(FRAME)) {
            *into = *from;
        }
        let mean = frame[..FRAME].iter().sum::<f32>() / FRAME as f32;
        for sample in &mut frame[..FRAME] {
            *sample -= mean;
        }
        for n in (1..FRAME).rev() {
            frame[n] -= PRE_EMPHASIS * frame[n - 1];
        }
        frame[0] -= PRE_EMPHASIS * frame[0];
        for (sample, weight) in frame.iter_mut().zip(&self.window) {
            *sample *= weight;
        }
        let power = self.fourier.power(&frame);
        std::array::from_fn(|band| {
            let (first, weights) = &self.bands[band];
            let energy: f32 = weights
                .iter()
                .zip(&power[*first..])
                .map(|(weight, power)| weight * power)
                .sum();
            energy.max(f32::EPSILON).ln()
        })
    }
}

impl Default for FilterBank {
    fn default() -> Self {
        Self::new()
    }
}

fn mel(hertz: f32) -> f32 {
    1127.0 * (1.0 + hertz / 700.0).ln()
}

/// Triangles evenly spread on the mel scale, each overlapping its
/// neighbours by half.
fn bands() -> Vec<(usize, Vec<f32>)> {
    let low = mel(LOWEST);
    let width = (mel(RATE / 2.0) - low) / (BANDS + 1) as f32;
    (0..BANDS)
        .map(|band| {
            let left = low + band as f32 * width;
            let weights: Vec<f32> = (0..BINS)
                .map(|bin| {
                    let at = (mel(bin as f32 * RATE / SIZE as f32) - left) / width;
                    at.min(2.0 - at).max(0.0)
                })
                .collect();
            let first = weights.iter().position(|w| *w > 0.0).unwrap_or(0);
            let last = weights.iter().rposition(|w| *w > 0.0).unwrap_or(0);
            (first, weights[first..=last].to_vec())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_every_10_ms_once_25_ms_are_there() {
        let mut bank = FilterBank::new();
        let mut frames = 0;
        for _ in 0..10 {
            bank.push(&[0.0; 160], &mut |frame| {
                frames += 1;
                assert!(frame.iter().all(|band| *band == f32::EPSILON.ln()));
            });
        }
        assert_eq!(frames, 8);
    }

    #[test]
    fn a_higher_tone_is_in_a_higher_band() {
        let loudest = |hertz: f32| {
            let tone: Vec<f32> = (0..FRAME)
                .map(|n| (2.0 * PI * hertz * n as f32 / RATE).sin())
                .collect();
            let mut band = 0;
            FilterBank::new().push(&tone, &mut |frame| {
                band = (0..BANDS)
                    .max_by(|a, b| frame[*a].total_cmp(&frame[*b]))
                    .unwrap();
            });
            band
        };
        assert!(loudest(300.0) < loudest(1_000.0));
        assert!(loudest(1_000.0) < loudest(4_000.0));
    }
}
