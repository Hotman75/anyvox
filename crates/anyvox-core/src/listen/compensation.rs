//! Compensated gain of the capture, built on hypothesis H31 (not
//! validated): the per-application capture is assumed to follow the
//! application's volume, so while it is lowered, what is heard is
//! multiplied back by the inverse of the factor in effect when it was
//! captured, for the service to hear the original at its own level.
//! Measured on a virtual machine only; whether to keep this technique is
//! still to be decided.
//!
//! The gain never makes the capture clip: it is held under what brings
//! the block's peak to [`CEILING`].

use std::collections::VecDeque;

use crate::audio::fade::{DEFAULT_FADE, Ramp};
use crate::ports::clock::Timestamp;

/// Changes kept: well over the capture's delay at a change every 10 ms.
const MAX_CHANGES: usize = 64;

/// Smallest factor compensated (the 5 % floor, with a margin): the gain
/// never goes over its inverse.
const MIN_FACTOR: f32 = 0.01;

/// Highest peak the compensated capture reaches.
pub const CEILING: f32 = 0.98;

/// Gain needed to bring back a capture made at `factor` of the
/// application's own level.
pub fn compensating_gain(factor: f32) -> f32 {
    1.0 / factor.clamp(MIN_FACTOR, 1.0)
}

/// Factors applied to the application over time, and the gain that undoes
/// them on the capture.
#[derive(Clone, Debug)]
pub struct Compensation {
    /// `(from, factor)`, oldest first.
    changes: VecDeque<(Timestamp, f32)>,
    ramp: Ramp,
}

impl Default for Compensation {
    fn default() -> Self {
        Self::new()
    }
}

impl Compensation {
    /// No factor applied: unity gain.
    pub fn new() -> Self {
        Self {
            changes: VecDeque::new(),
            ramp: Ramp::with_duration(1.0, DEFAULT_FADE),
        }
    }

    /// The application is at `factor` of its own level from `from`.
    pub fn record(&mut self, from: Timestamp, factor: f32) {
        if self.changes.back().is_some_and(|(_, last)| *last == factor) {
            return;
        }
        if self.changes.len() == MAX_CHANGES {
            self.changes.pop_front();
        }
        self.changes.push_back((from, factor));
    }

    /// Factor in effect at `at` (the own level before any change).
    pub fn factor_at(&self, at: Timestamp) -> f32 {
        self.changes
            .iter()
            .rev()
            .find(|(from, _)| *from <= at)
            .map_or(1.0, |(_, factor)| *factor)
    }

    /// Multiplies `samples`, captured from `start`, by the gain undoing the
    /// factor then in effect (faded, so gain steps never click), held so
    /// the block never goes over [`CEILING`] through the gain.
    pub fn apply(&mut self, start: Timestamp, samples: &mut [f32]) {
        if self.changes.is_empty() && self.ramp.is_settled() && self.ramp.gain() == 1.0 {
            return;
        }
        let peak = peak(samples);
        let mut target = compensating_gain(self.factor_at(start));
        if peak > 0.0 {
            target = target.min((CEILING / peak).max(1.0));
        }
        self.ramp.set_target(target);
        self.ramp.apply(samples);
        // A fade down from a higher gain may still go over: scaled back.
        let raised = self::peak(samples);
        if raised > CEILING && raised > peak {
            let scale = CEILING.max(peak) / raised;
            samples.iter_mut().for_each(|s| *s *= scale);
        }
    }

    /// Back to unity gain at once (the sound was restored).
    pub fn clear(&mut self) {
        self.changes.clear();
        self.ramp.jump_to(1.0);
    }

    /// Whether no factor is recorded.
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

/// Largest magnitude of `samples`.
fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn gain_undoes_the_factor_in_effect_at_capture() {
        let mut compensation = Compensation::new();
        compensation.record(at(100), 0.5);
        compensation.record(at(200), 0.25);
        assert_eq!(compensation.factor_at(at(50)), 1.0);
        assert_eq!(compensation.factor_at(at(150)), 0.5);
        assert_eq!(compensation.factor_at(at(300)), 0.25);
        assert_eq!(compensating_gain(0.25), 4.0);
        assert_eq!(compensating_gain(0.0), 100.0);
    }

    #[test]
    fn brings_a_lowered_capture_back_to_its_level() {
        let mut compensation = Compensation::new();
        compensation.record(at(0), 0.25);
        // The first two blocks fade in; the next ones are exact.
        compensation.apply(at(10), &mut [0.1_f32; 480]);
        compensation.apply(at(20), &mut [0.1_f32; 480]);
        let mut samples = [0.1_f32; 480];
        compensation.apply(at(30), &mut samples);
        assert!(samples.iter().all(|s| (s - 0.4).abs() < 1e-6));
        compensation.clear();
        let mut samples = [0.1_f32; 480];
        compensation.apply(at(40), &mut samples);
        assert_eq!(samples, [0.1; 480]);
    }

    #[test]
    fn a_loud_capture_is_never_pushed_into_clipping() {
        let mut compensation = Compensation::new();
        compensation.record(at(0), 0.05);
        for t in 1..10 {
            let mut samples = [0.5_f32, -0.5, 0.01, 0.2];
            compensation.apply(at(t * 10), &mut samples);
            assert!(peak(&samples) <= CEILING + 1e-6, "{samples:?}");
        }
        // A quiet block after a loud one: the gain comes back up, no
        // overshoot on the way.
        let mut loud = [0.9_f32; 480];
        compensation.apply(at(200), &mut loud);
        assert!(peak(&loud) <= CEILING + 1e-6);
    }
}
