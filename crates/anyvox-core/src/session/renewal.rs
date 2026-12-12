//! Session renewal and gapless language change through a second session.
//!
//! Make-before-break: replacement session B opens while A keeps translating;
//! outgoing audio moves to B on a pause (or at once for a configuration
//! change, or at the latest shortly before A's deadline); A's remaining
//! translation is played to the end, then A is closed. These are the pure
//! decisions; the state machine sequences them.

use crate::ports::clock::Timestamp;
use crate::session::id::SessionId;
use crate::session::policy::Policy;
use crate::session::speech::Speech;

/// Why a session is being replaced, by increasing urgency of the switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenewReason {
    /// The session reached the renewal age.
    Age,
    /// The service announced the end of the session.
    GoAway,
    /// Language or voice changed: the replacement takes over as soon as it is ready.
    Config,
}

/// A replacement wanted but not opened yet (waiting for the shared slot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Wish {
    pub reason: RenewReason,
    /// No slot is requested before this instant (after a failed replacement).
    pub not_before: Timestamp,
}

impl Wish {
    /// Wish for `reason`, keeping the most urgent reason of `previous`.
    pub fn merge(previous: Option<Self>, reason: RenewReason, now: Timestamp) -> Self {
        match previous {
            Some(wish) => Self {
                reason: wish.reason.max(reason),
                not_before: wish.not_before,
            },
            None => Self {
                reason,
                not_before: now,
            },
        }
    }
}

/// Replacement session B, opening or ready, while A still carries the audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Replacement {
    pub session: SessionId,
    pub reason: RenewReason,
    pub opened_at: Timestamp,
    pub ready_at: Option<Timestamp>,
}

impl Replacement {
    /// Whether B fails to become ready in time.
    pub fn timed_out(&self, policy: &Policy, now: Timestamp) -> bool {
        self.ready_at.is_none() && now >= self.opened_at + policy.connect_timeout
    }

    /// Whether B, once ready, should take over from a session whose
    /// deadline is `deadline`.
    pub fn switch_due(
        &self,
        policy: &Policy,
        speech: &Speech,
        now: Timestamp,
        deadline: Timestamp,
    ) -> bool {
        if self.ready_at.is_none() {
            return false;
        }
        if self.reason == RenewReason::Config {
            return true;
        }
        let paused = speech
            .paused_for(now)
            .is_some_and(|pause| pause >= policy.switch_pause);
        paused || now + policy.switch_margin >= deadline
    }
}

/// Replaced session A, finishing its translated output after the switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drain {
    pub session: SessionId,
    pub switched_at: Timestamp,
    pub last_audible: Option<Timestamp>,
    /// The replacement B has produced sound, now waiting behind A's.
    pub successor_heard: bool,
}

impl Drain {
    /// Starts draining `session` at `now`.
    pub fn new(session: SessionId, now: Timestamp) -> Self {
        Self {
            session,
            switched_at: now,
            last_audible: None,
            successor_heard: false,
        }
    }

    /// A produced translated audio with sound at `now`.
    pub fn heard(&mut self, now: Timestamp) {
        self.last_audible = Some(now);
    }

    /// B produced translated audio with sound.
    pub fn successor_heard(&mut self) {
        self.successor_heard = true;
    }

    /// Whether A has finished: quiet for long enough since the switch, or
    /// drained for the longest allowed time. Quiet means `drain_quiet` once
    /// B has sound waiting, `drain_wait` before: A's last sentence may come
    /// late, and holding A open then delays nothing.
    pub fn done(&self, policy: &Policy, now: Timestamp) -> bool {
        let quiet_since = self
            .last_audible
            .map_or(self.switched_at, |heard| heard.max(self.switched_at));
        let quiet = if self.successor_heard {
            policy.drain_quiet
        } else {
            policy.drain_wait.max(policy.drain_quiet)
        };
        now >= quiet_since + quiet || now >= self.switched_at + policy.drain_max
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    fn ready(reason: RenewReason) -> Replacement {
        Replacement {
            session: crate::session::id::SessionIds::default().next_id(),
            reason,
            opened_at: at(0),
            ready_at: Some(at(300)),
        }
    }

    #[test]
    fn wishes_keep_the_most_urgent_reason() {
        let wish = Wish::merge(None, RenewReason::Age, at(5));
        assert_eq!(wish.not_before, at(5));
        let wish = Wish::merge(Some(wish), RenewReason::Config, at(9));
        assert_eq!(wish.reason, RenewReason::Config);
        assert_eq!(wish.not_before, at(5));
        let wish = Wish::merge(Some(wish), RenewReason::GoAway, at(9));
        assert_eq!(wish.reason, RenewReason::Config);
    }

    #[test]
    fn configuration_switches_as_soon_as_ready() {
        let policy = Policy::default();
        let mut speech = Speech::default();
        speech.start();
        let far = at(3_600_000);
        assert!(ready(RenewReason::Config).switch_due(&policy, &speech, at(400), far));
        let mut opening = ready(RenewReason::Config);
        opening.ready_at = None;
        assert!(!opening.switch_due(&policy, &speech, at(400), far));
    }

    #[test]
    fn age_switches_on_a_pause_or_before_the_deadline() {
        let policy = Policy::default();
        let mut speech = Speech::default();
        speech.start();
        let replacement = ready(RenewReason::Age);
        let deadline = at(60_000);
        assert!(!replacement.switch_due(&policy, &speech, at(1_000), deadline));
        assert!(replacement.switch_due(&policy, &speech, at(50_000), deadline));
        speech.end(at(1_000));
        assert!(!replacement.switch_due(&policy, &speech, at(1_299), deadline));
        assert!(replacement.switch_due(&policy, &speech, at(1_300), deadline));
    }

    #[test]
    fn opening_replacement_times_out() {
        let policy = Policy::default();
        let mut opening = ready(RenewReason::Age);
        opening.ready_at = None;
        assert!(!opening.timed_out(&policy, at(9_999)));
        assert!(opening.timed_out(&policy, at(10_000)));
    }

    #[test]
    fn drain_ends_after_quiet_or_at_the_limit() {
        let policy = Policy::default();
        let id = crate::session::id::SessionIds::default().next_id();
        let mut drain = Drain::new(id, at(1_000));
        drain.successor_heard();
        assert!(!drain.done(&policy, at(1_299)));
        assert!(drain.done(&policy, at(1_300)));
        drain.heard(at(1_200));
        assert!(!drain.done(&policy, at(1_499)));
        assert!(drain.done(&policy, at(1_500)));
        for ms in (1_200..12_000).step_by(100) {
            drain.heard(at(ms));
        }
        assert!(drain.done(&policy, at(11_000)));
    }

    #[test]
    fn drain_waits_longer_until_the_successor_has_sound() {
        let policy = Policy::default();
        let id = crate::session::id::SessionIds::default().next_id();
        let mut drain = Drain::new(id, at(1_000));
        drain.heard(at(1_100));
        assert!(!drain.done(&policy, at(1_400)));
        assert!(!drain.done(&policy, at(4_099)));
        assert!(drain.done(&policy, at(4_100)));
        // A's last sentence, late; then B speaks: 300 ms of quiet suffice.
        drain.heard(at(3_000));
        drain.successor_heard();
        assert!(!drain.done(&policy, at(3_299)));
        assert!(drain.done(&policy, at(3_300)));
    }
}
