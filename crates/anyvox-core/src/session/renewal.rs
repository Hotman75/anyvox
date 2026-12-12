//! Session renewal and gapless language change through a second session.
//!
//! Make-before-break: replacement session B opens while A keeps translating;
//! outgoing audio moves to B on a pause (or at once for a configuration
//! change, or at the latest shortly before A's deadline); A's remaining
//! translation is played to the end, then A is closed. These are the pure
//! decisions; the state machine sequences them.
//!
//! When A is done is a guess: the service is not known to mark the end of
//! its output for this model (`turnComplete` and `generationComplete` are
//! unconfirmed). After a switch made in a pause, A is judged finished on
//! quiet only once `drain_wait` has passed since its last audio was sent,
//! which covers the latency measured on the service (1.6 to 2.1 s at
//! worst): its last sentence may come after a quiet spell, while B already
//! has sound waiting. The price: B's translation, kept until A is closed,
//! may start up to that long late, in a pause, once per renewal. A switch
//! made while the user speaks (language change, or the deadline forcing it)
//! keeps the short quiet rule, so the output has no gap over 300 ms in the
//! middle of speech (validated criterion); a late last sentence of A may
//! still be cut there.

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
    /// deadline is `deadline`. `tail_running`: A's stream is still open
    /// after speech (its adaptive tail, see `session/tail.rs`); a switch in
    /// that pause would end A's stream and cut its last words, so it waits
    /// for the tail to end, unless the deadline is near.
    pub fn switch_due(
        &self,
        policy: &Policy,
        speech: &Speech,
        now: Timestamp,
        deadline: Timestamp,
        tail_running: bool,
    ) -> bool {
        if self.ready_at.is_none() {
            return false;
        }
        if self.reason == RenewReason::Config {
            return true;
        }
        if now + policy.switch_margin >= deadline {
            return true;
        }
        let paused = speech
            .paused_for(now)
            .is_some_and(|pause| pause >= policy.switch_pause);
        paused && !tail_running
    }
}

/// Replaced session A, finishing its translated output after the switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Drain {
    pub session: SessionId,
    pub switched_at: Timestamp,
    /// A is not closed on quiet before this instant (see [`Drain::new`]).
    pub wait_until: Timestamp,
    pub last_audible: Option<Timestamp>,
    /// The replacement B has produced sound, now waiting behind A's.
    pub successor_heard: bool,
}

impl Drain {
    /// Starts draining `session` at `now`. A switch made in a pause holds
    /// A open on quiet until `drain_wait` after `last_sent`, the last audio
    /// sent to A (the switch itself if A was still streaming, otherwise the
    /// end of its last stream); a switch made during speech does not.
    pub fn new(
        session: SessionId,
        now: Timestamp,
        policy: &Policy,
        in_pause: bool,
        last_sent: Timestamp,
    ) -> Self {
        let wait_until = if in_pause {
            last_sent.min(now) + policy.drain_wait
        } else {
            now
        };
        Self {
            session,
            switched_at: now,
            wait_until,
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

    /// Whether A has finished, or drained for the longest allowed time
    /// (`drain_max`). Finished means quiet since the switch for
    /// `drain_quiet` once B has sound waiting, `drain_wait` before (holding
    /// A open then delays nothing); and in any case not before
    /// `wait_until`, since A's last sentence may come that late even when
    /// B answers at once.
    pub fn done(&self, policy: &Policy, now: Timestamp) -> bool {
        let quiet_since = self
            .last_audible
            .map_or(self.switched_at, |heard| heard.max(self.switched_at));
        let quiet = if self.successor_heard {
            policy.drain_quiet
        } else {
            policy.drain_wait.max(policy.drain_quiet)
        };
        let finished = now >= quiet_since + quiet && now >= self.wait_until;
        finished || now >= self.switched_at + policy.drain_max
    }
}

#[cfg(test)]
#[path = "renewal_tests.rs"]
mod tests;
