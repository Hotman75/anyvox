//! The user's pause of a direction, as kept by the state machine: since
//! when it lasts, whether it cut a stream short, and the last translated
//! sound heard after that.
//!
//! While paused nothing is sent to the service and no new translation is
//! played; the sessions stay open until the idle closure (see
//! [`INACTIVITY_CLOSE`](crate::session::policy::INACTIVITY_CLOSE)).

use crate::ports::clock::Timestamp;
use crate::session::policy::Policy;

/// The pause of one direction, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hold {
    since: Option<Timestamp>,
    /// When the pause ended a stream that was still sending.
    cut_at: Option<Timestamp>,
    /// Last translated sound received after the cut.
    heard_at: Option<Timestamp>,
    /// Resumed while a session was opening: once ready, it waits for the
    /// next speech instead of being sent the audio held since the resume
    /// (the end of the aside).
    quiet_opening: bool,
}

impl Hold {
    /// Whether the direction is paused.
    pub fn is_paused(&self) -> bool {
        self.since.is_some()
    }

    /// Since when the direction is paused.
    pub fn since(&self) -> Option<Timestamp> {
        self.since
    }

    /// The pause began at `now`.
    pub fn start(&mut self, now: Timestamp) {
        *self = Self {
            since: Some(now),
            ..Self::default()
        };
    }

    /// The pause ended a stream still sending at `now`.
    pub fn cut(&mut self, now: Timestamp) {
        self.cut_at = Some(now);
    }

    /// Translated sound came at `now` while paused.
    pub fn heard(&mut self, now: Timestamp) {
        if self.cut_at.is_some() {
            self.heard_at = Some(now);
        }
    }

    /// Whether the phrase cut by the pause may still be translated at
    /// `now`: its first answer can take up to `first_audio_wait`, and a
    /// translation goes on until quiet for `tail_quiet`. Resumed then, the
    /// session would play the rest of the interrupted phrase.
    pub fn cut_phrase_pending(&self, policy: &Policy, now: Timestamp) -> bool {
        let Some(cut_at) = self.cut_at else {
            return false;
        };
        now < cut_at + policy.first_audio_wait
            || self
                .heard_at
                .is_some_and(|heard| now < heard + policy.tail_quiet)
    }

    /// The pause ended; `opening`, a session was being opened (or waited
    /// for) at that moment.
    pub fn end(&mut self, opening: bool) {
        *self = Self {
            quiet_opening: opening,
            ..Self::default()
        };
    }

    /// Whether the session opening since the resume must wait for the next
    /// speech (nothing held for it until then).
    pub fn quiet_opening(&self) -> bool {
        self.quiet_opening
    }

    /// The next speech began, or the direction no longer waits for a
    /// session: the opening goes back to the usual rules.
    pub fn opening_settled(&mut self) {
        self.quiet_opening = false;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn a_pause_without_a_cut_leaves_nothing_pending() {
        let mut hold = Hold::default();
        hold.start(at(0));
        hold.heard(at(100));
        assert!(hold.is_paused());
        assert!(!hold.cut_phrase_pending(&Policy::default(), at(200)));
    }

    #[test]
    fn a_cut_phrase_stays_pending_while_its_translation_may_come() {
        let policy = Policy::default();
        let mut hold = Hold::default();
        hold.start(at(0));
        hold.cut(at(0));
        let first = policy.first_audio_wait.as_millis() as u64;
        assert!(hold.cut_phrase_pending(&policy, at(first - 1)));
        assert!(!hold.cut_phrase_pending(&policy, at(first)));
        hold.heard(at(first + 1_000));
        let quiet = policy.tail_quiet.as_millis() as u64;
        assert!(hold.cut_phrase_pending(&policy, at(first + 1_000 + quiet - 1)));
        assert!(!hold.cut_phrase_pending(&policy, at(first + 1_000 + quiet)));
    }

    #[test]
    fn ending_ends_the_pause() {
        let mut hold = Hold::default();
        hold.start(at(5));
        hold.cut(at(5));
        hold.end(false);
        assert!(!hold.is_paused());
        assert_eq!(hold.since(), None);
        assert!(!hold.quiet_opening());
    }

    #[test]
    fn an_opening_resumed_stays_quiet_until_settled() {
        let mut hold = Hold::default();
        hold.start(at(5));
        hold.end(true);
        assert!(!hold.is_paused());
        assert!(hold.quiet_opening());
        hold.opening_settled();
        assert!(!hold.quiet_opening());
        hold.start(at(10));
        assert!(!hold.quiet_opening(), "a new pause starts clean");
    }
}
