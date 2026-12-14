//! Fades used when switching between translation and original voice.
//!
//! A [`Ramp`] is a gain that moves linearly to a target over a fixed number
//! of samples. Changing the target mid-ramp starts from the current gain, so
//! the gain never jumps. Once settled, the gain is exactly the target value,
//! which keeps unity-gain paths bit-exact.

use std::time::Duration;

use super::format::{INTERNAL_SAMPLE_RATE, samples_in};

/// Default fade length when switching routes.
pub const DEFAULT_FADE: Duration = Duration::from_millis(20);

/// Linear gain ramp, advanced one sample at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ramp {
    current: f32,
    target: f32,
    step: f32,
    remaining: usize,
    length: usize,
}

impl Ramp {
    /// A settled ramp at `gain` whose fades last `length` samples (at least one).
    pub fn new(gain: f32, length: usize) -> Self {
        Self {
            current: gain,
            target: gain,
            step: 0.0,
            remaining: 0,
            length: length.max(1),
        }
    }

    /// A settled ramp at `gain` whose fades last `duration` at the internal rate.
    pub fn with_duration(gain: f32, duration: Duration) -> Self {
        Self::new(gain, samples_in(INTERNAL_SAMPLE_RATE, duration))
    }

    /// Starts moving towards `target` from the current gain; does nothing if
    /// `target` is already the target.
    pub fn set_target(&mut self, target: f32) {
        if target == self.target {
            return;
        }
        self.target = target;
        self.remaining = self.length;
        self.step = (target - self.current) / self.length as f32;
    }

    /// Jumps to `gain` at once, without fading.
    pub fn jump_to(&mut self, gain: f32) {
        *self = Self::new(gain, self.length);
    }

    /// Gain the next call to [`Ramp::next_gain`] starts from.
    pub fn gain(&self) -> f32 {
        self.current
    }

    /// Gain the ramp is heading to.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// Samples left before the gain reaches its target.
    pub fn remaining(&self) -> usize {
        self.remaining
    }

    /// Whether the gain has reached its target.
    pub fn is_settled(&self) -> bool {
        self.remaining == 0
    }

    /// Advances one sample and returns the gain for that sample.
    pub fn next_gain(&mut self) -> f32 {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.current = if self.remaining == 0 {
                self.target
            } else {
                self.current + self.step
            };
        }
        self.current
    }

    /// Multiplies `samples` by the ramp, advancing one step per sample.
    pub fn apply(&mut self, samples: &mut [f32]) {
        if self.is_settled() {
            if self.current != 1.0 {
                let gain = self.current;
                samples.iter_mut().for_each(|s| *s *= gain);
            }
            return;
        }
        for sample in samples {
            *sample *= self.next_gain();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_target_exactly_after_length() {
        let mut ramp = Ramp::new(0.0, 4);
        ramp.set_target(1.0);
        let gains: Vec<f32> = (0..5).map(|_| ramp.next_gain()).collect();
        assert_eq!(gains, [0.25, 0.5, 0.75, 1.0, 1.0]);
        assert!(ramp.is_settled());
    }

    #[test]
    fn reversing_mid_ramp_does_not_jump() {
        let mut ramp = Ramp::new(0.0, 10);
        ramp.set_target(1.0);
        for _ in 0..4 {
            ramp.next_gain();
        }
        let before = ramp.gain();
        ramp.set_target(0.0);
        let after = ramp.next_gain();
        assert!((before - after).abs() <= 0.1 + f32::EPSILON);
        assert!(after < before);
    }

    #[test]
    fn unity_gain_is_bit_exact() {
        let mut ramp = Ramp::new(1.0, 8);
        let mut samples = [0.123_456_7, -0.987_654_3];
        let copy = samples;
        ramp.apply(&mut samples);
        assert_eq!(samples, copy);
    }

    #[test]
    fn duration_converts_to_samples() {
        let mut ramp = Ramp::with_duration(1.0, Duration::from_millis(10));
        ramp.set_target(0.0);
        let mut steps = 0;
        while !ramp.is_settled() {
            ramp.next_gain();
            steps += 1;
        }
        assert_eq!(steps, 480);
    }
}
