//! Speech activity as seen by the state machine.

use std::time::Duration;

use crate::ports::clock::Timestamp;

/// Whether the user is speaking, and since when they stopped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Speech {
    active: bool,
    ended_at: Option<Timestamp>,
}

impl Speech {
    /// Speech began.
    pub fn start(&mut self) {
        self.active = true;
    }

    /// Speech ended at `now`.
    pub fn end(&mut self, now: Timestamp) {
        if self.active {
            self.active = false;
            self.ended_at = Some(now);
        }
    }

    /// When the last speech ended, if any did.
    pub fn ended_at(&self) -> Option<Timestamp> {
        self.ended_at
    }

    /// Whether speech is in progress.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// How long speech has been paused at `now`; `None` while speaking,
    /// [`Duration::MAX`] if nobody has spoken yet.
    pub fn paused_for(&self, now: Timestamp) -> Option<Duration> {
        if self.active {
            return None;
        }
        Some(
            self.ended_at
                .map_or(Duration::MAX, |end| now.saturating_duration_since(end)),
        )
    }

    /// Whether speech is in progress or ended less than `tail` ago.
    pub fn within_tail(&self, now: Timestamp, tail: Duration) -> bool {
        self.paused_for(now).is_none_or(|pause| pause < tail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn tracks_pauses() {
        let mut speech = Speech::default();
        assert_eq!(speech.paused_for(at(0)), Some(Duration::MAX));
        speech.start();
        assert_eq!(speech.paused_for(at(100)), None);
        assert!(speech.within_tail(at(100), Duration::from_secs(2)));
        speech.end(at(1_000));
        assert_eq!(
            speech.paused_for(at(1_300)),
            Some(Duration::from_millis(300))
        );
        assert!(speech.within_tail(at(2_999), Duration::from_secs(2)));
        assert!(!speech.within_tail(at(3_000), Duration::from_secs(2)));
    }

    #[test]
    fn a_second_end_keeps_the_first_instant() {
        let mut speech = Speech::default();
        speech.start();
        speech.end(at(10));
        speech.end(at(500));
        assert_eq!(speech.paused_for(at(510)), Some(Duration::from_millis(500)));
    }
}
