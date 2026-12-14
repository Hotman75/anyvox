//! Counters of what the listener hears go wrong: holes in the translation
//! and ends of the audio stream sent while the translation was still coming.
//!
//! Counting only: nothing here changes what is played or sent. No audio and
//! no text is kept, only counts and durations.

use std::time::Duration;

use crate::ports::clock::Timestamp;

/// Silence between two translated sounds beyond which they belong to
/// different runs of sound.
const RUN_BREAK: Duration = Duration::from_millis(500);

/// A translation audible for less than this when the stream ends was cut
/// early.
const EARLY_END: Duration = Duration::from_secs(2);

/// Counters of one direction's playback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PlaybackStats {
    /// Times the playback buffer ran dry inside a response (after it began
    /// playing it, before its end) and audio then resumed.
    pub gaps: u64,
    /// Total duration of those holes, in milliseconds.
    pub gap_ms: u64,
    /// `audioStreamEnd` messages sent.
    pub stream_ends: u64,
    /// Of those, the ones sent while the translation had been audible for
    /// less than 2 s.
    pub early_stream_ends: u64,
}

impl PlaybackStats {
    /// Records a hole of `ms` milliseconds.
    pub fn record_gap(&mut self, ms: u64) {
        self.gaps = self.gaps.saturating_add(1);
        self.gap_ms = self.gap_ms.saturating_add(ms);
    }

    /// Takes the stream-end counters of `ends` and keeps the holes of `self`.
    pub fn with_stream_ends(mut self, ends: &PlaybackStats) -> Self {
        self.stream_ends = ends.stream_ends;
        self.early_stream_ends = ends.early_stream_ends;
        self
    }
}

/// Counts the ends of stream against what the listener was hearing, per
/// source of translated sound `K` (a session): only the end of the stream
/// whose own translation was audible can be early.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamEndTally<K> {
    /// Source of the current run of sound.
    source: Option<K>,
    run_start: Option<Timestamp>,
    last_heard: Option<Timestamp>,
    counts: PlaybackStats,
}

impl<K> Default for StreamEndTally<K> {
    fn default() -> Self {
        Self {
            source: None,
            run_start: None,
            last_heard: None,
            counts: PlaybackStats::default(),
        }
    }
}

impl<K: Copy + PartialEq> StreamEndTally<K> {
    /// Translated sound of `source` arrived at `now`.
    pub fn heard(&mut self, source: K, now: Timestamp) {
        let continues = self.source == Some(source)
            && self
                .last_heard
                .is_some_and(|last| now.saturating_duration_since(last) < RUN_BREAK);
        if !continues {
            self.run_start = Some(now);
        }
        self.source = Some(source);
        self.last_heard = Some(now);
    }

    /// The stream of `source` was ended at `now`; `by_user`: because the
    /// user switched translation off (never early: nothing more is played).
    pub fn ended(&mut self, source: K, now: Timestamp, by_user: bool) {
        self.counts.stream_ends = self.counts.stream_ends.saturating_add(1);
        let audible = !by_user
            && self.source == Some(source)
            && self
                .last_heard
                .is_some_and(|last| now.saturating_duration_since(last) < RUN_BREAK);
        let early = audible
            && self
                .run_start
                .is_some_and(|start| now.saturating_duration_since(start) < EARLY_END);
        if early {
            self.counts.early_stream_ends = self.counts.early_stream_ends.saturating_add(1);
        }
    }

    /// The counters so far (only the stream-end fields are set).
    pub fn counts(&self) -> PlaybackStats {
        self.counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn end_during_fresh_sound_is_early() {
        let mut tally = StreamEndTally::default();
        tally.heard(1, at(1_000));
        tally.heard(1, at(1_250));
        tally.ended(1, at(1_300), false);
        assert_eq!(tally.counts().stream_ends, 1);
        assert_eq!(tally.counts().early_stream_ends, 1);
    }

    #[test]
    fn end_after_long_sound_or_silence_is_not_early() {
        let mut tally = StreamEndTally::default();
        for ms in (1_000..4_000).step_by(250) {
            tally.heard(1, at(ms));
        }
        tally.ended(1, at(4_000), false);
        tally.ended(1, at(9_000), false);
        assert_eq!(tally.counts().stream_ends, 2);
        assert_eq!(tally.counts().early_stream_ends, 0);
    }

    #[test]
    fn end_without_any_sound_is_counted_only_as_an_end() {
        let mut tally = StreamEndTally::<u8>::default();
        tally.ended(1, at(500), false);
        assert_eq!(tally.counts().stream_ends, 1);
        assert_eq!(tally.counts().early_stream_ends, 0);
    }

    /// A replaced session's stream ended at the end of its drain, while
    /// its replacement is heard: not early.
    #[test]
    fn end_of_another_source_while_one_is_heard_is_not_early() {
        let mut tally = StreamEndTally::default();
        tally.heard(1, at(1_000));
        tally.heard(2, at(1_250));
        tally.ended(1, at(1_300), false);
        assert_eq!(tally.counts().stream_ends, 1);
        assert_eq!(tally.counts().early_stream_ends, 0);
    }

    /// Switched off by the user while the translation was heard: not early.
    #[test]
    fn end_asked_by_the_user_is_not_early() {
        let mut tally = StreamEndTally::default();
        tally.heard(1, at(1_000));
        tally.ended(1, at(1_100), true);
        assert_eq!(tally.counts().stream_ends, 1);
        assert_eq!(tally.counts().early_stream_ends, 0);
    }
}
