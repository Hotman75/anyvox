//! Tells a computer too slow for real-time sound: how long the output ran
//! dry lately because audio was not handed over in time (an audio thread or
//! the engine woken up late), whatever the network and the service do.

use std::collections::VecDeque;
use std::time::Duration;

use crate::audio::format::{INTERNAL_SAMPLE_RATE, duration_of};
use crate::ports::clock::Timestamp;

/// How far back holes count.
const WINDOW: Duration = Duration::from_secs(10);

/// Holes adding up to this within [`WINDOW`] are heard as stutter; a single
/// late wake-up (a few 10 ms blocks) is not.
const STUTTER: Duration = Duration::from_millis(100);

/// Sums the holes of one output over the last [`WINDOW`].
#[derive(Clone, Debug, Default)]
pub struct StallTracker {
    /// Total reported last, in samples; `None` until the first report.
    last_total: Option<u64>,
    recent: VecDeque<(Timestamp, Duration)>,
    total: Duration,
    /// The next holes have a known cause (see [`Self::excuse_next`]).
    excused: bool,
}

impl StallTracker {
    /// The engine was just held up by its own work on the devices (opening
    /// a stream takes a while): holes made meanwhile are added to the
    /// total, but do not tell a slow computer.
    pub fn excuse_next(&mut self) {
        self.excused = true;
    }

    /// The output filled `total_samples` with silence since it was opened
    /// (a smaller total than before: it was reopened). Returns whether the
    /// holes of the last seconds add up to stutter.
    pub fn on_total(&mut self, total_samples: u64, now: Timestamp) -> bool {
        let added = match self.last_total {
            Some(last) if total_samples >= last => total_samples - last,
            // First report, or another stream: what came before is not ours.
            _ => 0,
        };
        self.last_total = Some(total_samples);
        let excused = std::mem::take(&mut self.excused);
        if added > 0 {
            let samples = usize::try_from(added).unwrap_or(usize::MAX);
            let hole = duration_of(INTERNAL_SAMPLE_RATE, samples);
            self.total = self.total.saturating_add(hole);
            if !excused {
                self.recent.push_back((now, hole));
            }
        }
        while self
            .recent
            .front()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) > WINDOW)
        {
            self.recent.pop_front();
        }
        self.recent.iter().map(|(_, hole)| *hole).sum::<Duration>() >= STUTTER
    }

    /// Duration of every hole counted since the first report.
    pub fn total(&self) -> Duration {
        self.total
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 ms of samples.
    const BLOCK: u64 = INTERNAL_SAMPLE_RATE as u64 / 100;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn the_first_total_is_only_a_starting_point() {
        let mut stalls = StallTracker::default();
        assert!(!stalls.on_total(BLOCK * 500, at(0)));
        assert_eq!(stalls.total(), Duration::ZERO);
    }

    #[test]
    fn a_short_hole_is_not_stutter_repeated_ones_are() {
        let mut stalls = StallTracker::default();
        stalls.on_total(0, at(0));
        assert!(!stalls.on_total(BLOCK * 3, at(1_000)));
        assert!(!stalls.on_total(BLOCK * 6, at(2_000)));
        assert!(stalls.on_total(BLOCK * 10, at(3_000)));
        assert_eq!(stalls.total(), Duration::from_millis(100));
        // The first holes are old: no more stutter.
        assert!(!stalls.on_total(BLOCK * 10, at(11_500)));
    }

    #[test]
    fn a_hole_made_by_a_device_change_is_counted_but_is_no_stutter() {
        let mut stalls = StallTracker::default();
        stalls.on_total(0, at(0));
        stalls.excuse_next();
        assert!(!stalls.on_total(BLOCK * 30, at(300)));
        assert_eq!(stalls.total(), Duration::from_millis(300));
        // Only that one is excused.
        assert!(stalls.on_total(BLOCK * 40, at(400)));
    }

    #[test]
    fn a_reopened_output_starts_over() {
        let mut stalls = StallTracker::default();
        stalls.on_total(BLOCK * 100, at(0));
        assert!(!stalls.on_total(BLOCK * 20, at(10)));
        assert_eq!(stalls.total(), Duration::ZERO);
    }
}
