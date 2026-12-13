//! When each recorded output sample was heard, on the wall clock.
//!
//! A recording starts at a known instant and runs at 48 kHz, except where
//! the playback device ran dry: it then played silence that the recording
//! does not hold. Those gaps are kept so a sample's position still maps to
//! the instant it was heard.

use std::time::Instant;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;

/// Silence played but not recorded: `samples` long, before recorded
/// sample `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    /// Recorded sample the silence came before.
    pub at: usize,
    /// Length of the silence, in samples.
    pub samples: u64,
}

/// Wall-clock position of a recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeline {
    start: Instant,
    gaps: Vec<Gap>,
}

impl Timeline {
    /// A recording heard from `start`, with `gaps` in increasing order.
    pub fn new(start: Instant, gaps: Vec<Gap>) -> Self {
        Self { start, gaps }
    }

    /// Seconds from `origin` to the instant recorded sample `index` was
    /// heard; negative when before `origin`.
    pub fn seconds_from(&self, origin: Instant, index: usize) -> f64 {
        let silence: u64 = self
            .gaps
            .iter()
            .take_while(|gap| gap.at <= index)
            .map(|gap| gap.samples)
            .sum();
        let played = index as f64 + silence as f64;
        let offset = played / f64::from(INTERNAL_SAMPLE_RATE);
        signed_seconds(origin, self.start) + offset
    }
}

/// `to - from` in seconds, negative when `to` is earlier.
pub fn signed_seconds(from: Instant, to: Instant) -> f64 {
    match to.checked_duration_since(from) {
        Some(after) => after.as_secs_f64(),
        None => -from.duration_since(to).as_secs_f64(),
    }
}

/// Seconds of `samples` at 48 kHz.
pub fn samples_to_seconds(samples: usize) -> f64 {
    samples as f64 / f64::from(INTERNAL_SAMPLE_RATE)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const RATE: usize = INTERNAL_SAMPLE_RATE as usize;

    #[test]
    fn maps_positions_through_gaps() {
        let origin = Instant::now();
        let start = origin + Duration::from_secs(1);
        let timeline = Timeline::new(
            start,
            vec![Gap {
                at: RATE,
                samples: RATE as u64 / 2,
            }],
        );
        assert!((timeline.seconds_from(origin, 0) - 1.0).abs() < 1e-6);
        assert!((timeline.seconds_from(origin, RATE / 2) - 1.5).abs() < 1e-6);
        // Half a second of silence was played before sample RATE.
        assert!((timeline.seconds_from(origin, RATE) - 2.5).abs() < 1e-6);
    }

    #[test]
    fn earlier_instants_are_negative() {
        let origin = Instant::now() + Duration::from_secs(2);
        let timeline = Timeline::new(origin - Duration::from_secs(2), Vec::new());
        assert!((timeline.seconds_from(origin, RATE) + 1.0).abs() < 1e-6);
        assert!((signed_seconds(origin, origin) - 0.0).abs() < 1e-9);
    }

    #[test]
    fn converts_samples() {
        assert!((samples_to_seconds(RATE * 3) - 3.0).abs() < 1e-9);
    }
}
