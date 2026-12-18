//! Fourier transform of [`SIZE`] real samples, all that the spectrum of a
//! voice needs.

use std::f32::consts::PI;

/// Samples transformed at once.
pub const SIZE: usize = 512;

/// Frequencies given back: the highest one, at half the rate, is left out.
pub const BINS: usize = SIZE / 2;

/// The transform, its constants worked out once.
#[derive(Clone, Debug)]
pub struct Fourier {
    turns: Vec<(f32, f32)>,
}

impl Fourier {
    /// Ready to transform.
    pub fn new() -> Self {
        let turns = (0..BINS)
            .map(|k| {
                let angle = -2.0 * PI * k as f32 / SIZE as f32;
                (angle.cos(), angle.sin())
            })
            .collect();
        Self { turns }
    }

    /// Power of each frequency of `samples`.
    pub fn power(&self, samples: &[f32; SIZE]) -> [f32; BINS] {
        let mut values = [(0.0_f32, 0.0_f32); SIZE];
        for (index, sample) in samples.iter().enumerate() {
            let reversed = index.reverse_bits() >> (usize::BITS - SIZE.trailing_zeros());
            values[reversed].0 = *sample;
        }
        let mut half = 1;
        while half < SIZE {
            let step = BINS / half;
            for start in (0..SIZE).step_by(2 * half) {
                for k in 0..half {
                    let (cos, sin) = self.turns[k * step];
                    let (a, b) = (values[start + k], values[start + k + half]);
                    let turned = (b.0 * cos - b.1 * sin, b.0 * sin + b.1 * cos);
                    values[start + k] = (a.0 + turned.0, a.1 + turned.1);
                    values[start + k + half] = (a.0 - turned.0, a.1 - turned.1);
                }
            }
            half *= 2;
        }
        std::array::from_fn(|k| values[k].0 * values[k].0 + values[k].1 * values[k].1)
    }
}

impl Default for Fourier {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pure_tone_is_all_on_its_own_frequency() {
        let tone = std::array::from_fn(|n| (2.0 * PI * 20.0 * n as f32 / SIZE as f32).cos());
        let power = Fourier::new().power(&tone);
        assert!((power[20] - (SIZE * SIZE / 4) as f32).abs() < 1.0);
        let rest: f32 = power.iter().sum::<f32>() - power[20];
        assert!(rest < 0.01, "{rest}");
    }
}
