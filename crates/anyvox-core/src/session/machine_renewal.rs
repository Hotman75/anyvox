//! Progress of a live session in [`Machine`]: end of the stream after
//! speech, renewal by a replacement session, the switch to it, the drain of
//! the replaced one, and the loss of the main session.

use super::{Live, Machine, Main, Phase, Slot};
use crate::ports::clock::Timestamp;
use crate::session::action::Action;
use crate::session::close_reason::CloseReason;
use crate::session::policy::Policy;
use crate::session::renewal::{Drain, RenewReason, Replacement, Wish};
use crate::session::speech::Speech;
use crate::session::tail::Tail;

impl Machine {
    /// Timers and renewal steps of a live session, after any event.
    pub(super) fn progress(
        &mut self,
        mut live: Live,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        let policy = self.policy;
        if let Some(until) = live.flush_until
            && now >= until
        {
            // Gave up waiting for the held audio: the tail counts from here.
            live.flush_until = None;
            live.tail.flushed(until);
        }
        if live.sending
            && live.flush_until.is_none()
            && live.tail.is_over(&policy, &self.speech, now)
        {
            out.push(Action::EndAudioStream(live.main.session));
            live.sending = false;
            live.idle_since = now;
            live.last_sent = now;
        }
        if let Some(drain) = live.drain
            && drain.done(&policy, now)
        {
            self.close(drain.session, now, out);
            live.drain = None;
        }
        if let Some(replacement) = live.replacement
            && replacement.timed_out(&policy, now)
        {
            self.close(replacement.session, now, out);
            live.replacement = None;
            self.retry_replacement_later(&mut live, replacement.reason, now);
        }
        let busy = live.replacement.is_some() || live.drain.is_some();
        if !busy && live.wish.is_none() && now >= live.main.ready_at + policy.renew_at_age {
            live.wish = Some(Wish::merge(None, RenewReason::Age, now));
        }
        if !busy
            && self.closing.is_empty()
            && self.slot == Slot::Held
            && let Some(wish) = live.wish
            && now >= wish.not_before
        {
            let session = self.ids.next_id();
            out.push(Action::Open(session));
            // Opened with the latest configuration: a change still waiting
            // for its burst to settle is carried by this replacement.
            let reason = if self.config.is_pending() {
                self.config.clear();
                RenewReason::Config
            } else {
                wish.reason
            };
            live.replacement = Some(Replacement {
                session,
                reason,
                opened_at: now,
                ready_at: None,
            });
            live.wish = None;
        }
        // Held audio still going out to A is not split between A and B.
        let flushing = live.flush_until.is_some_and(|until| now < until);
        if let Some(replacement) = live.replacement
            && !flushing
            && replacement.switch_due(&policy, &self.speech, now, live.main.deadline, live.sending)
        {
            Self::switch(&mut live, replacement, &policy, &self.speech, now, out);
        }
        let busy = live.replacement.is_some() || live.drain.is_some();
        if !busy && !live.sending && now >= live.idle_since + policy.idle_close {
            self.close(live.main.session, now, out);
            return Phase::Dormant;
        }
        Phase::Live(live)
    }

    /// Outgoing audio moves from A to the ready replacement B; A drains.
    /// Made in a pause, the switch ends the phrase with A's stream: the rest
    /// of the speech tail goes to no one, and B starts with the next speech.
    fn switch(
        live: &mut Live,
        replacement: Replacement,
        policy: &Policy,
        speech: &Speech,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) {
        let replaced = live.main.session;
        let last_sent = if live.sending { now } else { live.last_sent };
        let in_pause = !speech.is_active();
        if live.sending {
            out.push(Action::EndAudioStream(replaced));
            if in_pause {
                live.sending = false;
                live.idle_since = now;
                live.last_sent = now;
            }
        }
        let ready_at = replacement.ready_at.unwrap_or(now);
        live.main = Main {
            session: replacement.session,
            ready_at,
            deadline: ready_at + policy.assumed_lifetime,
        };
        live.tail = Tail::default();
        live.replacement = None;
        live.drain = Some(Drain::new(replaced, now, policy, in_pause, last_sent));
    }

    /// The main session ended on its own.
    pub(super) fn main_lost(
        &mut self,
        mut live: Live,
        reason: CloseReason,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        if let Some(drain) = live.drain.take() {
            self.close(drain.session, now, out);
        }
        if let Some(cause) = reason.block_cause() {
            if let Some(replacement) = live.replacement {
                self.close(replacement.session, now, out);
            }
            return self.blocked_by(cause, out);
        }
        if let Some(replacement) = live.replacement.take() {
            return match replacement.ready_at {
                Some(ready_at) => {
                    live.main = Main {
                        session: replacement.session,
                        ready_at,
                        deadline: ready_at + self.policy.assumed_lifetime,
                    };
                    live.tail = Tail::default();
                    // As in `switch`: A's held audio and tail are gone with
                    // it; in a pause, B starts with the next speech instead
                    // of being sent (and billed) the rest of A's tail.
                    live.flush_until = None;
                    if live.sending && !self.speech.is_active() {
                        live.sending = false;
                        live.idle_since = now;
                        live.last_sent = now;
                    }
                    self.progress(live, now, out)
                }
                None => {
                    self.waiting_since.get_or_insert(now);
                    Phase::Connecting {
                        session: replacement.session,
                        opened_at: replacement.opened_at,
                    }
                }
            };
        }
        match reason {
            reason if reason.is_network() => {
                Self::report(reason, out);
                self.enter_backoff(now)
            }
            _ if self.wants_session(now) => self.connect(now, out),
            _ => Phase::Dormant,
        }
    }

    pub(super) fn retry_replacement_later(
        &mut self,
        live: &mut Live,
        reason: RenewReason,
        now: Timestamp,
    ) {
        live.renew_failures = live.renew_failures.saturating_add(1);
        let reason = live.wish.map_or(reason, |wish| wish.reason.max(reason));
        live.wish = Some(Wish {
            reason,
            not_before: now + self.policy.backoff.delay(live.renew_failures),
        });
    }
}
