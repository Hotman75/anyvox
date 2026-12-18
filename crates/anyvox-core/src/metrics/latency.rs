//! Latency from speech onset to first translated sound.
//!
//! A measurement starts at the estimated start of speech (the capture
//! instant of the block where speech was detected, moved back by the
//! detector's own delay), and ends when translated audio starts being
//! written to the output after a stretch of more than [`RESUME_GAP`]
//! without any (the start of a translated response; a shorter gap is the
//! same response resuming after a playback hiccup). An onset while a
//! response is already playing is measured against the next response, so
//! the tail of a previous answer never yields a near-zero delay; but once
//! that onset's speech is over and translated sound went on after it, the
//! ongoing response answered it, and new speech replaces it (otherwise a
//! detector restarting in the middle of a sentence would leave an onset that
//! the next sentence's answer measures seconds too late). An onset
//! left unanswered [`ANSWER_WINDOW`] after its speech ended is forgotten, so
//! a later answer to later speech is not measured against it. Only
//! durations are kept: no audio, no text.

use std::collections::VecDeque;
use std::time::Duration;

use crate::ports::clock::Timestamp;

/// Measurements kept for the median.
pub const DEFAULT_WINDOW: usize = 20;

/// An onset is forgotten this long after its speech ended without any
/// translated response.
pub const ANSWER_WINDOW: Duration = Duration::from_secs(5);

/// Translated audio resuming after a shorter gap is the same response.
pub const RESUME_GAP: Duration = Duration::from_millis(500);

/// Measures onset-to-first-sound delays and keeps the recent ones.
#[derive(Clone, Debug)]
pub struct LatencyTracker {
    onset: Option<Timestamp>,
    /// When the speech of the pending onset ended, if it did.
    speech_ended: Option<Timestamp>,
    /// Last block of translated audio written.
    last_translated: Option<Timestamp>,
    recent: VecDeque<Duration>,
    window: usize,
    last: Option<Duration>,
}

impl LatencyTracker {
    /// A tracker keeping the last `window` measurements (at least one).
    pub fn new(window: usize) -> Self {
        let window = window.max(1);
        Self {
            onset: None,
            speech_ended: None,
            last_translated: None,
            recent: VecDeque::with_capacity(window),
            window,
            last: None,
        }
    }

    /// Speech began at `at` (estimated capture instant). The earliest
    /// onset not yet answered nor expired is kept.
    pub fn speech_started(&mut self, at: Timestamp) {
        self.expire(at);
        if self.answered_by_ongoing_response() {
            self.onset = None;
        }
        self.speech_ended = None;
        if self.onset.is_none() {
            self.onset = Some(at);
        }
    }

    /// Speech ended at `at`: the pending onset now waits at most
    /// [`ANSWER_WINDOW`] for its answer.
    pub fn speech_ended(&mut self, at: Timestamp) {
        if self.onset.is_some() {
            self.speech_ended = Some(at);
        }
    }

    /// One block was written to the output at `now`, holding translated
    /// audio or not. Returns the delay measured by this block, if any.
    pub fn block_written(&mut self, now: Timestamp, translated: bool) -> Option<Duration> {
        self.expire(now);
        if !translated {
            return None;
        }
        let starts = self
            .last_translated
            .is_none_or(|last| now.saturating_duration_since(last) > RESUME_GAP);
        self.last_translated = Some(now);
        if !starts {
            return None;
        }
        let onset = self.onset.take()?;
        self.speech_ended = None;
        let latency = now.saturating_duration_since(onset);
        self.record(latency);
        Some(latency)
    }

    /// Adds a measurement to the recent ones.
    pub fn record(&mut self, latency: Duration) {
        if self.recent.len() == self.window {
            self.recent.pop_front();
        }
        self.recent.push_back(latency);
        self.last = Some(latency);
    }

    /// Whether the pending onset's speech is over and translated sound was
    /// written after it: the response playing when it began went on and
    /// answered it.
    fn answered_by_ongoing_response(&self) -> bool {
        match (self.onset, self.speech_ended, self.last_translated) {
            (Some(onset), Some(_), Some(last)) => last > onset,
            _ => false,
        }
    }

    /// Forgets an onset left unanswered for too long.
    fn expire(&mut self, now: Timestamp) {
        if let Some(ended) = self.speech_ended
            && now.saturating_duration_since(ended) >= ANSWER_WINDOW
        {
            self.onset = None;
            self.speech_ended = None;
        }
    }

    /// Forgets the pending onset (translation switched off or purged).
    pub fn cancel(&mut self) {
        self.onset = None;
        self.speech_ended = None;
        self.last_translated = None;
    }

    /// Most recent measurement.
    pub fn last(&self) -> Option<Duration> {
        self.last
    }

    /// Median of the recent measurements (the lower middle one when even).
    pub fn median(&self) -> Option<Duration> {
        self.percentile(50)
    }

    /// `percent`-th percentile of the recent measurements, nearest rank.
    pub fn percentile(&self, percent: u8) -> Option<Duration> {
        if self.recent.is_empty() {
            return None;
        }
        let mut sorted: Vec<Duration> = self.recent.iter().copied().collect();
        sorted.sort_unstable();
        let percent = usize::from(percent.min(100));
        let rank = (percent * sorted.len()).div_ceil(100).max(1);
        sorted.get(rank - 1).copied()
    }

    /// Measurements kept, oldest first.
    pub fn recent(&self) -> impl Iterator<Item = Duration> + '_ {
        self.recent.iter().copied()
    }
}

impl Default for LatencyTracker {
    fn default() -> Self {
        Self::new(DEFAULT_WINDOW)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn measures_onset_to_first_translated_block() {
        let mut tracker = LatencyTracker::default();
        tracker.speech_started(at(1_000));
        assert_eq!(tracker.block_written(at(1_500), false), None);
        assert_eq!(
            tracker.block_written(at(2_200), true),
            Some(Duration::from_millis(1_200))
        );
        // Later blocks of the same response measure nothing.
        assert_eq!(tracker.block_written(at(2_210), true), None);
        assert_eq!(tracker.last(), Some(Duration::from_millis(1_200)));
    }

    #[test]
    fn onset_during_a_response_waits_for_the_next_one() {
        let mut tracker = LatencyTracker::default();
        tracker.speech_started(at(0));
        tracker.block_written(at(1_000), true);
        tracker.speech_started(at(1_100));
        assert_eq!(tracker.block_written(at(1_110), true), None);
        tracker.block_written(at(1_200), false);
        assert_eq!(
            tracker.block_written(at(2_600), true),
            Some(Duration::from_millis(1_500))
        );
    }

    #[test]
    fn keeps_the_earliest_unanswered_onset_and_cancels() {
        let mut tracker = LatencyTracker::default();
        tracker.speech_started(at(100));
        tracker.speech_started(at(400));
        tracker.cancel();
        assert_eq!(tracker.block_written(at(400), true), None);
        tracker.speech_started(at(1_000));
        tracker.block_written(at(1_010), false);
        assert_eq!(
            tracker.block_written(at(1_300), true),
            Some(Duration::from_millis(300))
        );
    }

    #[test]
    fn median_and_percentile_over_a_bounded_window() {
        let mut tracker = LatencyTracker::new(3);
        for (onset, sound) in [(0, 100), (1_000, 1_300), (2_000, 2_200), (3_000, 3_400)] {
            tracker.speech_started(at(onset));
            tracker.block_written(at(sound), true);
            tracker.block_written(at(sound + 10), false);
        }
        // Window holds 300, 200, 400 ms.
        assert_eq!(tracker.recent().count(), 3);
        assert_eq!(tracker.median(), Some(Duration::from_millis(300)));
        assert_eq!(tracker.percentile(95), Some(Duration::from_millis(400)));
        assert_eq!(LatencyTracker::default().median(), None);
    }

    #[test]
    fn unanswered_onset_expires() {
        let mut tracker = LatencyTracker::default();
        tracker.speech_started(at(0));
        tracker.speech_ended(at(1_000));
        // No answer: speech much later is measured from its own start.
        tracker.speech_started(at(20_000));
        assert_eq!(
            tracker.block_written(at(21_000), true),
            Some(Duration::from_millis(1_000))
        );

        tracker.speech_started(at(30_000));
        tracker.speech_ended(at(31_000));
        assert_eq!(tracker.block_written(at(36_000), false), None);
        // An answer after the window is not measured against that onset.
        assert_eq!(tracker.block_written(at(36_010), true), None);
    }

    #[test]
    fn onset_redetected_mid_sentence_is_answered_by_the_ongoing_response() {
        // Sequence seen end to end: the detector releases then restarts in
        // the middle of a sentence while its translation plays.
        let mut tracker = LatencyTracker::default();
        tracker.speech_started(at(4_610));
        assert_eq!(
            tracker.block_written(at(5_460), true),
            Some(Duration::from_millis(850))
        );
        tracker.speech_ended(at(6_200));
        tracker.speech_started(at(6_220));
        tracker.block_written(at(6_300), true);
        tracker.speech_ended(at(6_800));
        tracker.block_written(at(7_000), true);
        tracker.block_written(at(7_100), false);
        // Next sentence, under ANSWER_WINDOW after the previous one ended:
        // measured from its own start, not from the restart at 6.22 s.
        tracker.speech_started(at(9_610));
        assert_eq!(
            tracker.block_written(at(10_200), true),
            Some(Duration::from_millis(590))
        );
    }

    #[test]
    fn a_pause_before_any_answer_keeps_the_first_onset() {
        let mut tracker = LatencyTracker::default();
        tracker.speech_started(at(1_010));
        tracker.speech_ended(at(1_500));
        tracker.speech_started(at(1_570));
        assert_eq!(
            tracker.block_written(at(1_960), true),
            Some(Duration::from_millis(950))
        );
    }

    #[test]
    fn a_response_resuming_after_a_hiccup_is_not_measured() {
        let mut tracker = LatencyTracker::default();
        tracker.speech_started(at(0));
        assert!(tracker.block_written(at(1_000), true).is_some());
        tracker.speech_started(at(1_050));
        // A 100 ms gap in the same response.
        assert_eq!(tracker.block_written(at(1_100), false), None);
        assert_eq!(tracker.block_written(at(1_200), true), None);
        // The next response, after a real pause.
        assert_eq!(tracker.block_written(at(1_300), false), None);
        assert_eq!(
            tracker.block_written(at(2_550), true),
            Some(Duration::from_millis(1_500))
        );
    }
}
