//! When the audio stream of a phrase may end: the adaptive send tail.
//!
//! Measured on the service (14/12/2026): it produces the translation only
//! while it receives audio; neither `audioStreamEnd` nor a stop in sending
//! makes it finish what it has not said yet. With a latency of 2 to 3 s, a
//! fixed tail of 2 s after speech cuts the last words. So silence keeps
//! going to the session at real time after speech for at least
//! `speech_tail`, then as long as its translation still has sound (quiet
//! for less than `tail_quiet`), and never more than `tail_max`, a
//! safeguard: every second sent is billed, silence included.
//!
//! Sending continuously (the "listen" mode), the stream ends only after
//! `continuous_idle` without speech, once the translation is quiet
//! ([`Tail::is_over_after`]).
//!
//! The tail counts from the later of the end of speech and the end of the
//! held audio's flush: audio held while the session opened goes out in a
//! burst, and its translation comes only after it was received.
//!
//! Until the phrase has had any translated sound, "quiet" proves nothing:
//! the first answer may still be on its way (measured up to 2.7 s after
//! speech). The tail then lasts `first_audio_wait` instead of
//! `speech_tail`, so a short phrase ("yes", "thanks") is not lost.
//!
//! A phrase begun within the previous one's tail does not count the sound
//! that follows as its own until the translation has fallen quiet for
//! `tail_quiet` after the new phrase began: that sound may be the previous
//! phrase's late translation,
//! and taking it for the new phrase's would end a short new phrase's
//! stream after `speech_tail`, before its own answer came.
//!
//! Sending continuously, `continuous_idle` counts from the last speech
//! only; a late flush (held audio sent after a reconnection) delays the
//! end by a phrase's tail at most, not by a whole `continuous_idle`.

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
    /// The current phrase began within the previous one's tail: sound is
    /// taken for the previous phrase's until a quiet of `tail_quiet` after
    /// the new phrase began.
    carry: Option<Carry>,
}

/// The previous phrase's translation, possibly still coming.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Carry {
    /// Its last sound, or the start of the new phrase if none came since.
    last: Timestamp,
}

impl Tail {
    /// The main session produced translated audio with sound at `now`.
    /// `policy` gives the quiet that separates the previous phrase's
    /// translation from the current one's.
    pub fn heard(&mut self, policy: &Policy, now: Timestamp) {
        self.last_audible = Some(now);
        match self.carry.as_mut() {
            Some(carry) if now.saturating_duration_since(carry.last) >= policy.tail_quiet => {
                self.carry = None;
                self.heard_in_phrase = true;
            }
            Some(carry) => carry.last = now,
            None => self.heard_in_phrase = true,
        }
    }

    /// A new phrase began: its first translated sound is awaited again.
    /// `in_tail`: it began within the previous phrase's tail, whose
    /// translation may still be coming (answered or not yet): sound is
    /// taken for it until a quiet of `tail_quiet` after `now`.
    pub fn phrase_started(&mut self, in_tail: bool, now: Timestamp) {
        self.carry = in_tail.then_some(Carry { last: now });
        self.heard_in_phrase = false;
    }

    /// When the main session last produced translated audio with sound.
    pub fn last_audible(&self) -> Option<Timestamp> {
        self.last_audible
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
        let minimum = if self.heard_in_phrase {
            policy.speech_tail
        } else {
            policy
                .first_audio_wait
                .max(policy.speech_tail)
                .min(policy.tail_max)
        };
        self.over(
            policy,
            pause,
            (minimum, policy.tail_max),
            (minimum, policy.tail_max),
            now,
        )
    }

    /// Whether a continuous stream may end at `now`, nobody having spoken
    /// for `quiet` (see `Machine::quiet_for`): at least `continuous_idle`
    /// without speech, and a phrase's tail after the flush
    /// (`first_audio_wait`, within `tail_max`), and the translation quiet
    /// for `tail_quiet`; or `tail_max` more at most.
    pub fn is_over_after(&self, policy: &Policy, quiet: Duration, now: Timestamp) -> bool {
        let minimum = policy.continuous_idle;
        let after_flush = policy
            .first_audio_wait
            .max(policy.speech_tail)
            .min(policy.tail_max);
        self.over(
            policy,
            quiet,
            (minimum, minimum.saturating_add(policy.tail_max)),
            (after_flush, policy.tail_max),
            now,
        )
    }

    /// Whether, `pause` after speech, the tail is over: `pause` and the
    /// time since the flush each reached their minimum (`pause_bounds.0`,
    /// `flush_bounds.0`), and the translation is quiet or both reached
    /// their maximum (`.1`).
    fn over(
        &self,
        policy: &Policy,
        pause: Duration,
        pause_bounds: (Duration, Duration),
        flush_bounds: (Duration, Duration),
        now: Timestamp,
    ) -> bool {
        let since_flush = self
            .flushed_at
            .map_or(Duration::MAX, |at| now.saturating_duration_since(at));
        if pause < pause_bounds.0 || since_flush < flush_bounds.0 {
            return false;
        }
        let quiet = self
            .last_audible
            .is_none_or(|heard| now.saturating_duration_since(heard) >= policy.tail_quiet);
        quiet || (pause >= pause_bounds.1 && since_flush >= flush_bounds.1)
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
        tail.heard(&policy, at(1_000));
        assert!(!tail.is_over(&policy, &speech, at(2_999)));
        assert!(tail.is_over(&policy, &speech, at(3_000)));
    }

    #[test]
    fn a_phrase_without_sound_yet_waits_for_its_first_answer() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let tail = Tail::default();
        assert!(!tail.is_over(&policy, &speech, at(3_000)));
        assert!(!tail.is_over(&policy, &speech, at(4_999)));
        assert!(tail.is_over(&policy, &speech, at(5_000)));
    }

    #[test]
    fn a_short_phrase_answered_late_is_heard_to_the_end() {
        // "Yes": 400 ms of speech, first answer 2.7 s after it, 300 ms long.
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        assert!(!tail.is_over(&policy, &speech, at(3_700)));
        tail.heard(&policy, at(3_700));
        tail.heard(&policy, at(3_950));
        assert!(!tail.is_over(&policy, &speech, at(5_949)));
        assert!(tail.is_over(&policy, &speech, at(5_950)));
    }

    #[test]
    fn a_new_phrase_awaits_its_own_first_answer() {
        let policy = Policy::default();
        let mut tail = Tail::default();
        tail.heard(&policy, at(500));
        tail.phrase_started(false, at(0));
        let speech = ended_at(1_000);
        assert!(!tail.is_over(&policy, &speech, at(3_000)));
        assert!(tail.is_over(&policy, &speech, at(5_000)));
    }

    #[test]
    fn the_first_answer_wait_never_exceeds_the_limit() {
        let policy = Policy {
            first_audio_wait: Duration::from_secs(30),
            ..Policy::default()
        };
        let speech = ended_at(1_000);
        assert!(!Tail::default().is_over(&policy, &speech, at(20_999)));
        assert!(Tail::default().is_over(&policy, &speech, at(21_000)));
    }

    #[test]
    fn sound_still_coming_stretches_the_tail() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        tail.heard(&policy, at(3_500));
        assert!(!tail.is_over(&policy, &speech, at(3_000)));
        assert!(!tail.is_over(&policy, &speech, at(5_499)));
        assert!(tail.is_over(&policy, &speech, at(5_500)));
    }

    #[test]
    fn endless_sound_stops_at_the_limit() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        tail.heard(&policy, at(20_990));
        assert!(!tail.is_over(&policy, &speech, at(20_999)));
        assert!(tail.is_over(&policy, &speech, at(21_000)));
    }

    /// Never over while the translation is audible, within `tail_max`.
    #[test]
    fn audible_translation_keeps_the_stream_open() {
        let policy = Policy::default();
        let speech = ended_at(1_000);
        let mut tail = Tail::default();
        for ms in (1_000..15_000).step_by(250) {
            tail.heard(&policy, at(ms));
            assert!(!tail.is_over(&policy, &speech, at(ms + 100)), "{ms} ms");
        }
        assert!(tail.is_over(&policy, &speech, at(14_750 + 2_000)));
    }

    /// Continuous stream: a long pause does not end it before
    /// `continuous_idle`, then it ends once the translation is quiet.
    #[test]
    fn a_continuous_stream_ends_after_the_idle_time_once_quiet() {
        let policy = Policy::default();
        let mut tail = Tail::default();
        tail.heard(&policy, at(5_000));
        let quiet = |ms: u64| Duration::from_millis(ms);
        assert!(!tail.is_over_after(&policy, quiet(10_000), at(11_000)));
        assert!(!tail.is_over_after(&policy, quiet(29_999), at(31_000)));
        assert!(tail.is_over_after(&policy, quiet(30_000), at(31_000)));
        tail.heard(&policy, at(30_500));
        assert!(!tail.is_over_after(&policy, quiet(30_000), at(31_000)));
        assert!(tail.is_over_after(&policy, quiet(32_500), at(32_500)));
        // A translation that never falls quiet: `tail_max` more at most.
        tail.heard(&policy, at(60_000));
        assert!(!tail.is_over_after(&policy, quiet(49_999), at(60_000)));
        assert!(tail.is_over_after(&policy, quiet(50_000), at(60_000)));
    }

    #[test]
    fn a_late_flush_restarts_the_tail() {
        let policy = Policy::default();
        let speech = ended_at(500);
        let mut tail = Tail::default();
        tail.heard(&policy, at(1_000));
        tail.flushed(at(3_000));
        assert!(!tail.is_over(&policy, &speech, at(4_999)));
        assert!(tail.is_over(&policy, &speech, at(5_000)));
    }

    /// A short phrase said within the previous one's tail: the previous
    /// translation's late sound is not taken for its answer, so its tail
    /// still waits for its own first answer and its translation is heard.
    #[test]
    fn a_short_phrase_in_the_previous_tail_waits_for_its_own_answer() {
        let policy = Policy::default();
        let mut tail = Tail::default();
        tail.heard(&policy, at(1_000));
        // Phrase 2: 400 ms, said while phrase 1's tail runs.
        tail.phrase_started(true, at(2_000));
        let speech = ended_at(2_400);
        // Phrase 1's translation, late, during and after phrase 2.
        for ms in (2_000..=3_000).step_by(100) {
            tail.heard(&policy, at(ms));
        }
        // `speech_tail` after phrase 2, quiet for `tail_quiet`: still open,
        // phrase 2's answer may still be coming.
        assert!(!tail.is_over(&policy, &speech, at(5_000)));
        assert!(!tail.is_over(&policy, &speech, at(6_399)));
        // Phrase 2's answer, after a quiet: its own.
        tail.heard(&policy, at(5_200));
        tail.heard(&policy, at(5_500));
        assert!(!tail.is_over(&policy, &speech, at(7_499)));
        assert!(tail.is_over(&policy, &speech, at(7_500)));
    }

    /// Phrase 1 unanswered when phrase 2 starts: the next sound is phrase
    /// 1's, phrase 2 still waits for its own.
    #[test]
    fn an_unanswered_previous_phrase_takes_the_next_sound() {
        let policy = Policy::default();
        let mut tail = Tail::default();
        tail.phrase_started(true, at(1_000));
        let speech = ended_at(1_400);
        tail.heard(&policy, at(1_500));
        assert!(!tail.is_over(&policy, &speech, at(5_399)));
        assert!(tail.is_over(&policy, &speech, at(5_400)));
    }

    /// Phrase 1 last heard long before phrase 2 begins: its late sound
    /// just after phrase 2 began is still taken for phrase 1's, the quiet
    /// that counts being the one after phrase 2 began.
    #[test]
    fn the_quiet_that_frees_a_new_phrase_comes_after_it_began() {
        let policy = Policy::default();
        let mut tail = Tail::default();
        tail.heard(&policy, at(1_000));
        tail.phrase_started(true, at(3_500));
        let speech = ended_at(3_900);
        tail.heard(&policy, at(3_600));
        // Not phrase 2's answer: it still waits `first_audio_wait`.
        assert!(!tail.is_over(&policy, &speech, at(7_899)));
        assert!(tail.is_over(&policy, &speech, at(7_900)));
    }

    /// Continuous stream reconnected: the held audio's late flush delays
    /// the end by a phrase's tail, not by a whole `continuous_idle`.
    #[test]
    fn a_late_flush_does_not_restart_the_continuous_idle_time() {
        let policy = Policy::default();
        let mut tail = Tail::default();
        tail.flushed(at(29_000));
        let quiet = |ms: u64| Duration::from_millis(ms);
        assert!(!tail.is_over_after(&policy, quiet(30_000), at(30_000)));
        assert!(!tail.is_over_after(&policy, quiet(32_999), at(32_999)));
        assert!(tail.is_over_after(&policy, quiet(33_000), at(33_000)));
    }
}
