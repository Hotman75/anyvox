//! When the audio stream of a phrase may end: the adaptive send tail.
//!
//! Unconfirmed hypothesis: the service produces the translation only
//! while it receives audio; neither `audioStreamEnd` nor a stop in sending
//! makes it finish what it has not said yet. With a latency of 2 to 3 s, a
//! fixed tail of 2 s after speech cuts the last words. So silence keeps
//! going to the session after speech for at least `speech_tail`, then as
//! long as its translation still has sound (quiet for less than
//! `tail_quiet`), and never more than `tail_max`: every second sent is
//! billed, silence included.
//!
//! The tail counts from the later of the end of speech and the end of the
//! held audio's flush: audio held while the session opened goes out in a
//! burst, and its translation comes only after it was received.
//!
//! Until the phrase has had any translated sound, "quiet" proves nothing:
//! the first answer may still be on its way (measured up to 2.7 s after
//! speech). The tail then lasts `first_audio_wait` instead of
//! `speech_tail`, so a short phrase ("yes", "thanks") is not lost.

use std::time::Duration;

use crate::ports::clock::Timestamp;
use crate::session::policy::Policy;
use crate::session::speech::Speech;

/// What the tail of the main session's current stream depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tail {
    /// When the main session last produced translated audio with sound.
    last_audible: Option<Timestamp>,
    /// When the audio held while the session opened was all sent (or the
    /// flush gave up waiting).
    flushed_at: Option<Timestamp>,
    /// Translated audio with sound came since the current phrase began.
    heard_in_phrase: bool,
}

impl Tail {
    /// The main session produced translated audio with sound at `now`.
    pub fn heard(&mut self, now: Timestamp) {
        self.last_audible = Some(now);
        self.heard_in_phrase = true;
    }

    /// A new phrase began: its first translated sound is awaited again.
    pub fn phrase_started(&mut self) {
        self.heard_in_phrase = false;
    }

    /// The held audio finished going out at `at`.
    pub fn flushed(&mut self, at: Timestamp) {
        self.flushed_at = Some(at);
    }

    /// Whether the stream may end at `now`: speech is over for at least
    /// `speech_tail` (`first_audio_wait` while the phrase has had no
    /// translated sound), and the translation has been quiet for
    /// `tail_quiet` or the tail reached `tail_max`.
    pub fn is_over(&self, policy: &Policy, speech: &Speech, now: Timestamp) -> bool {
        let Some(pause) = speech.paused_for(now) else {
            return false;
        };
        let since_flush = self
            .flushed_at
            .map_or(Duration::MAX, |at| now.saturating_duration_since(at));
        let elapsed = pause.min(since_flush);
        let minimum = if self.heard_in_phrase {
            policy.speech_tail
        } else {
            policy
                .first_audio_wait
                .max(policy.speech_tail)
                .min(policy.tail_max)
        };
        if elapsed < minimum {
            return false;
        }
        let quiet = self
            .last_audible
            .is_none_or(|heard| now.saturating_duration_since(heard) >= policy.tail_quiet);
        quiet || elapsed >= policy.tail_max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    fn ended_at(ms: u64) -> Speech {
        let mut speech = Speech::default();
        speech.start();
        speech.end(at(ms));
        speech
    }

    #[test]
    fn never_over_while_speaking() {
        let mut speech = Speech::default();
        speech.start();
        assert!(!Tail::default().is_over(&Policy::default(), &speech, at(60_000)));
    }

    #[test]
    fn quiet_translation_ends_after_the_minimum_tail() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        tail.heard(at(1_500));
        assert!(!tail.is_over(&policy, &speech, at(2_999)));
        assert!(tail.is_over(&policy, &speech, at(3_000)));
    }

    #[test]
    fn a_phrase_without_sound_yet_waits_for_its_first_answer() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let tail = Tail::default();
        assert!(!tail.is_over(&policy, &speech, at(3_000)));
        assert!(!tail.is_over(&policy, &speech, at(4_199)));
        assert!(tail.is_over(&policy, &speech, at(4_200)));
    }

    #[test]
    fn a_short_phrase_answered_late_is_heard_to_the_end() {
        // "Yes": 400 ms of speech, first answer 2.7 s after it, 300 ms long.
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        assert!(!tail.is_over(&policy, &speech, at(3_700)));
        tail.heard(at(3_700));
        tail.heard(at(3_950));
        assert!(!tail.is_over(&policy, &speech, at(4_699)));
        assert!(tail.is_over(&policy, &speech, at(4_700)));
    }

    #[test]
    fn a_new_phrase_awaits_its_own_first_answer() {
        let policy = Policy::default();
        let mut tail = Tail::default();
        tail.heard(at(500));
        tail.phrase_started();
        let speech = ended_at(1_000);
        assert!(!tail.is_over(&policy, &speech, at(3_000)));
        assert!(tail.is_over(&policy, &speech, at(4_200)));
    }

    #[test]
    fn the_first_answer_wait_never_exceeds_the_limit() {
        let policy = Policy {
            first_audio_wait: Duration::from_secs(9),
            ..Policy::default()
        };
        let speech = ended_at(1_000);
        assert!(Tail::default().is_over(&policy, &speech, at(7_000)));
    }

    #[test]
    fn sound_still_coming_stretches_the_tail() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        tail.heard(at(3_500));
        assert!(!tail.is_over(&policy, &speech, at(3_000)));
        assert!(!tail.is_over(&policy, &speech, at(4_249)));
        assert!(tail.is_over(&policy, &speech, at(4_250)));
    }

    #[test]
    fn endless_sound_stops_at_the_limit() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        tail.heard(at(6_990));
        assert!(!tail.is_over(&policy, &speech, at(6_999)));
        assert!(tail.is_over(&policy, &speech, at(7_000)));
    }

    #[test]
    fn a_late_flush_restarts_the_tail() {
        let policy = Policy::default();
        let speech = ended_at(500);
        let mut tail = Tail::default();
        tail.heard(at(1_000));
        tail.flushed(at(3_000));
        assert!(!tail.is_over(&policy, &speech, at(4_999)));
        assert!(tail.is_over(&policy, &speech, at(5_000)));
    }
}
