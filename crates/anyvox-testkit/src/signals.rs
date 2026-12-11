//! Deterministic synthetic signals (mono `f32`).

use std::f32::consts::TAU;
use std::time::Duration;

use anyvox_core::audio::format::samples_in;

/// `duration` of digital silence.
pub fn silence(sample_rate: u32, duration: Duration) -> Vec<f32> {
    vec![0.0; samples_in(sample_rate, duration)]
}

/// Sine wave of `frequency` hertz and peak `amplitude`, starting at phase 0.
pub fn sine(sample_rate: u32, frequency: f32, amplitude: f32, duration: Duration) -> Vec<f32> {
    let step = TAU * frequency / sample_rate as f32;
    (0..samples_in(sample_rate, duration))
        .map(|n| amplitude * (step * n as f32).sin())
        .collect()
}

/// Uniform white noise in `[-amplitude, amplitude]`, reproducible from `seed`.
pub fn white_noise(sample_rate: u32, amplitude: f32, duration: Duration, seed: u64) -> Vec<f32> {
    let mut rng = XorShift::new(seed);
    (0..samples_in(sample_rate, duration))
        .map(|_| amplitude * rng.next_bipolar())
        .collect()
}

/// Speech-like signal: voiced syllables (harmonic tone around 100-220 Hz
/// with a 3-6 Hz syllabic envelope) separated by short pauses, peaking near
/// 0.5. Starts with a syllable; reproducible from `seed`.
pub fn speech_like(sample_rate: u32, duration: Duration, seed: u64) -> Vec<f32> {
    const HARMONICS: usize = 8;
    let total = samples_in(sample_rate, duration);
    let rate = sample_rate as f32;
    let mut rng = XorShift::new(seed);
    let mut out = Vec::with_capacity(total);
    let mut phase = 0.0_f32;

    while out.len() < total {
        let syllable = samples_in(sample_rate, Duration::from_millis(rng.range(150, 350)));
        let pitch = 100.0 + 120.0 * rng.next_unit();
        for n in 0..syllable {
            let t = n as f32 / syllable as f32;
            let envelope = (std::f32::consts::PI * t).sin().powi(2);
            let glide = pitch * (1.0 + 0.1 * (1.0 - t));
            phase = (phase + TAU * glide / rate) % TAU;
            let voiced: f32 = (1..=HARMONICS)
                .map(|k| (phase * k as f32).sin() / k as f32)
                .sum();
            out.push(0.5 * envelope * voiced / 2.0 + 0.01 * envelope * rng.next_bipolar());
        }
        let pause = samples_in(sample_rate, Duration::from_millis(rng.range(60, 250)));
        out.extend(std::iter::repeat_n(0.0, pause));
    }
    out.truncate(total);
    out
}

/// Concatenates signals in order.
pub fn concat(parts: &[&[f32]]) -> Vec<f32> {
    parts.concat()
}

/// Small deterministic generator (xorshift64*), enough for test signals.
struct XorShift(u64);

impl XorShift {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `[0, 1)`.
    fn next_unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in `[-1, 1)`.
    fn next_bipolar(&mut self) -> f32 {
        2.0 * self.next_unit() - 1.0
    }

    /// Uniform integer in `[low, high)`.
    fn range(&mut self, low: u64, high: u64) -> u64 {
        low + self.next_u64() % (high - low)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assert_audio::{peak, rms};
    use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE as RATE;

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn lengths_follow_duration() {
        assert_eq!(silence(RATE, SECOND).len(), 48_000);
        assert_eq!(
            sine(16_000, 440.0, 0.5, Duration::from_millis(100)).len(),
            1_600
        );
        assert_eq!(white_noise(RATE, 0.1, SECOND, 1).len(), 48_000);
        assert_eq!(speech_like(RATE, SECOND, 1).len(), 48_000);
    }

    #[test]
    fn sine_has_expected_peak_and_rms() {
        let s = sine(RATE, 1_000.0, 0.5, SECOND);
        assert!((peak(&s) - 0.5).abs() < 1e-3);
        assert!((rms(&s) - 0.5 / 2f32.sqrt()).abs() < 1e-3);
        assert_eq!(s[0], 0.0);
    }

    #[test]
    fn noise_is_bounded_and_reproducible() {
        let a = white_noise(RATE, 0.2, SECOND, 7);
        assert!(peak(&a) <= 0.2);
        assert!(rms(&a) > 0.05);
        assert_eq!(a, white_noise(RATE, 0.2, SECOND, 7));
        assert_ne!(a, white_noise(RATE, 0.2, SECOND, 8));
    }

    #[test]
    fn speech_like_has_syllables_and_pauses() {
        let s = speech_like(RATE, Duration::from_secs(3), 3);
        assert!(peak(&s) < 1.0);
        assert!(peak(&s) > 0.2);
        assert!(s[0..10].iter().all(|x| x.abs() < 0.05));
        let silent_blocks = s.chunks(480).filter(|b| peak(b) == 0.0).count();
        assert!(silent_blocks > 10, "{silent_blocks}");
        assert_eq!(s, speech_like(RATE, Duration::from_secs(3), 3));
    }

    #[test]
    fn concat_keeps_order() {
        assert_eq!(concat(&[&[1.0], &[2.0, 3.0]]), vec![1.0, 2.0, 3.0]);
    }
}
