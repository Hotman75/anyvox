//! Holes heard because the playback thread itself was woken up too late: the
//! engine played all it had and went on with nothing. The silence the thread
//! writes does not show them, since it is only added once it wakes up.

use std::time::{Duration, Instant};

use anyvox_core::audio::format::{INTERNAL_SAMPLE_RATE, duration_of};

/// The engine takes audio one period (10 ms) at a time: a lateness under
/// that may not be a hole.
const PERIOD: Duration = Duration::from_millis(10);

/// What the engine held after the last write.
#[derive(Clone, Copy, Debug)]
pub(super) struct LastWrite {
    at: Instant,
    queued: usize,
}

impl LastWrite {
    /// The engine holds `queued` frames at `at`.
    pub(super) fn new(at: Instant, queued: usize) -> Self {
        Self { at, queued }
    }

    /// Frames missing at `now`, the engine holding `padding` frames: none
    /// while it still has some.
    pub(super) fn missing(&self, padding: usize, now: Instant) -> usize {
        if padding > 0 {
            return 0;
        }
        let held = duration_of(INTERNAL_SAMPLE_RATE, self.queued);
        let hole = now.saturating_duration_since(self.at).saturating_sub(held);
        if hole < PERIOD {
            return 0;
        }
        (hole.as_secs_f64() * f64::from(INTERNAL_SAMPLE_RATE)) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PERIOD_FRAMES: usize = INTERNAL_SAMPLE_RATE as usize / 100;

    #[test]
    fn a_thread_on_time_leaves_no_hole() {
        let start = Instant::now();
        let last = LastWrite::new(start, PERIOD_FRAMES);
        assert_eq!(last.missing(0, start + PERIOD), 0);
        assert_eq!(last.missing(0, start + Duration::from_millis(15)), 0);
    }

    #[test]
    fn a_late_thread_leaves_what_the_engine_did_not_have() {
        let start = Instant::now();
        let last = LastWrite::new(start, PERIOD_FRAMES * 4);
        let late = start + Duration::from_millis(100);
        let missing = last.missing(0, late);
        assert!(missing.abs_diff(PERIOD_FRAMES * 6) <= 1, "{missing}");
        assert_eq!(last.missing(1, late), 0, "the engine still had audio");
    }
}
