//! Adaptive safety margin of the playback buffer.
//!
//! When the translation keeps breaking up (two holes within 10 s), the
//! buffer waits for 100 ms more audio before starting or resuming, up to a
//! ceiling of 600 ms of pre-fill. After 60 s without a hole the margin falls
//! back to zero (nominal pre-fill).
//!
//! Time is counted in samples played (the processing thread pulls on a
//! steady cadence), so the margin is deterministic and needs no clock.

use std::time::Duration;

use super::format::{INTERNAL_SAMPLE_RATE, samples_in};

/// Margin added each time holes come close together.
pub const MARGIN_STEP: Duration = Duration::from_millis(100);
/// Largest pre-fill the margin may lead to (nominal pre-fill + margin).
pub const MARGIN_CEILING: Duration = Duration::from_millis(600);
/// Two holes closer than this raise the margin.
pub const MARGIN_WINDOW: Duration = Duration::from_secs(10);
/// Time without a hole after which the margin returns to zero.
pub const MARGIN_CALM: Duration = Duration::from_secs(60);

/// Settings of the adaptive margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MarginConfig {
    /// Margin added each time holes come close together.
    pub step: Duration,
    /// Largest pre-fill the margin may lead to.
    pub ceiling: Duration,
    /// Two holes closer than this raise the margin.
    pub window: Duration,
    /// Time without a hole after which the margin returns to zero.
    pub calm: Duration,
}

impl Default for MarginConfig {
    fn default() -> Self {
        Self {
            step: MARGIN_STEP,
            ceiling: MARGIN_CEILING,
            window: MARGIN_WINDOW,
            calm: MARGIN_CALM,
        }
    }
}

/// Extra samples the buffer gathers on top of its nominal thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AdaptiveMargin {
    step: usize,
    max: usize,
    window: u64,
    calm: u64,
    extra: usize,
    /// Sample clock of the last hole.
    last_gap: Option<u64>,
}

impl AdaptiveMargin {
    /// A zero margin whose ceiling leaves room above `prefill` samples.
    pub(crate) fn new(config: MarginConfig, prefill: usize) -> Self {
        let rate = INTERNAL_SAMPLE_RATE;
        Self {
            step: samples_in(rate, config.step),
            max: samples_in(rate, config.ceiling).saturating_sub(prefill),
            window: u64::try_from(samples_in(rate, config.window)).unwrap_or(u64::MAX),
            calm: u64::try_from(samples_in(rate, config.calm)).unwrap_or(u64::MAX),
            extra: 0,
            last_gap: None,
        }
    }

    /// A hole was heard at sample clock `now`.
    pub(crate) fn on_gap(&mut self, now: u64) {
        if self
            .last_gap
            .is_some_and(|last| now.saturating_sub(last) <= self.window)
        {
            self.extra = self.extra.saturating_add(self.step).min(self.max);
        }
        self.last_gap = Some(now);
    }

    /// Time moved on to sample clock `now`: a long calm drops the margin.
    pub(crate) fn tick(&mut self, now: u64) {
        if self.extra > 0
            && self
                .last_gap
                .is_some_and(|last| now.saturating_sub(last) >= self.calm)
        {
            self.extra = 0;
        }
    }

    /// Extra samples to gather, in addition to the nominal thresholds.
    pub(crate) fn extra(&self) -> usize {
        self.extra
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: u64 = 48;

    fn margin() -> AdaptiveMargin {
        AdaptiveMargin::new(MarginConfig::default(), 300 * MS as usize)
    }

    #[test]
    fn one_hole_does_not_raise_the_margin() {
        let mut m = margin();
        m.on_gap(0);
        m.on_gap(11_000 * MS);
        assert_eq!(m.extra(), 0);
    }

    #[test]
    fn two_holes_in_ten_seconds_raise_it_up_to_the_ceiling() {
        let mut m = margin();
        m.on_gap(0);
        m.on_gap(5_000 * MS);
        assert_eq!(m.extra(), 100 * MS as usize);
        for i in 0..10 {
            m.on_gap((6_000 + i * 1_000) * MS);
        }
        assert_eq!(m.extra(), 300 * MS as usize);
    }

    #[test]
    fn a_minute_without_holes_returns_to_nominal() {
        let mut m = margin();
        m.on_gap(0);
        m.on_gap(1_000 * MS);
        m.tick(60_000 * MS);
        assert_eq!(m.extra(), 100 * MS as usize);
        m.tick(61_000 * MS);
        assert_eq!(m.extra(), 0);
    }
}
