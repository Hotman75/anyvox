//! Progress of a live session in [`Machine`]: end of the stream after
//! speech (or, sending continuously, after a long silence), renewal by a
//! replacement session, the switch to it, the drain of the replaced one
//! (fed silence while its stream was open, its stream ended once done), and
//! the loss of the main session.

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
        let capped =
            live.sending && self.sends_continuously() && self.continuous_silent(&live, now);
        if capped {
            // Nothing worth translating for a long time (music, noise):
            // the stream ends; speech then opens streams as when sending
            // speech only, until a long speech (see `rearm_continuous`).
            self.continuous_capped = Some(now);
        }
        if live.sending && (capped || (live.flush_until.is_none() && self.stream_over(&live, now)))
        {
            out.push(Action::EndAudioStream(live.main.session));
            live.sending = false;
            live.idle_since = now;
            live.last_sent = now;
        }
        if !live.sending
            && self.continuous_wanted(now)
            && self.enabled_at.is_some_and(|on| on >= live.idle_since)
        {
            // Continuous sending chosen (or translation unblocked) since
            // the stream ended: it opens again at once.
            live.sending = true;
            live.stream_since = now;
        }
        // A renewal of main waits for the drain: once main's end (a GoAway)
        // leaves just the time to open and switch to a replacement before
        // `switch_margin`, the drain is cut short.
        let main_due = live.wish.is_some()
            && now + policy.switch_margin + policy.connect_timeout >= live.main.deadline;
        if let Some(drain) = live.drain
            && (drain.done(&policy, now) || main_due)
        {
            if drain.feeding {
                // Its translation is over: the stream fed silence ends.
                out.push(Action::EndAudioStream(drain.session));
            }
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
        // Renewed at its age, or as close to its deadline.
        let renew_lead = policy.assumed_lifetime.saturating_sub(policy.renew_at_age);
        if !busy
            && live.wish.is_none()
            && (now >= live.main.ready_at + policy.renew_at_age
                || now + renew_lead >= live.main.deadline)
        {
            let reason = if live.main.deadline < live.main.ready_at + policy.assumed_lifetime {
                RenewReason::GoAway
            } else {
                RenewReason::Age
            };
            live.wish = Some(Wish::merge(None, reason, now));
        }
        // Paused, nothing to carry over to a replacement: main closes instead
        // (once the phrase the pause cut is over), and the next speech after
        // the resume opens a new session.
        let paused = self.hold.is_paused();
        if paused && !busy && live.wish.is_some() && !self.hold.cut_phrase_pending(&policy, now) {
            self.close(live.main.session, now, out);
            return Phase::Dormant;
        }
        if !busy
            && !paused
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
        // Sending continuously, the stream is always open: a pause is the
        // moment to switch, A being fed silence to finish.
        let tail_running = live.sending && !self.sends_continuously();
        if let Some(replacement) = live.replacement
            && !flushing
            && replacement.switch_due(&policy, &self.speech, now, live.main.deadline, tail_running)
        {
            let continuous = self.sends_continuously();
            Self::switch(
                &mut live,
                replacement,
                &policy,
                &self.speech,
                continuous,
                now,
            );
        }
        let busy = live.replacement.is_some() || live.drain.is_some();
        if !busy && !live.sending && now >= live.idle_since + policy.idle_close {
            self.close(live.main.session, now, out);
            return Phase::Dormant;
        }
        Phase::Live(live)
    }

    /// Outgoing audio moves from A to the ready replacement B; A drains.
    /// If A's stream was open, A is fed silence until its translation is
    /// quiet, then its stream ends (see [`Drain`]): nothing it still owes
    /// is lost. Made in a pause (and sending speech only), the switch ends
    /// the phrase on A's side: B starts with the next speech. Sending
    /// continuously, B takes the audio at once.
    fn switch(
        live: &mut Live,
        replacement: Replacement,
        policy: &Policy,
        speech: &Speech,
        continuous: bool,
        now: Timestamp,
    ) {
        let replaced = live.main.session;
        let feeding = live.sending;
        let in_pause = !speech.is_active();
        // Sending continuously, the stream carries silence after speech:
        // the last audio worth translating is the end of speech (or the
        // stream's start if nobody spoke since).
        let last_sent = match (live.sending, continuous && in_pause) {
            (true, true) => speech
                .ended_at()
                .map_or(live.stream_since, |end| end.max(live.stream_since)),
            (true, false) => now,
            (false, _) => live.last_sent,
        };
        if live.sending && in_pause && !continuous {
            live.sending = false;
            live.idle_since = now;
            live.last_sent = now;
        }
        let replaced_deadline = live.main.deadline;
        // The ceiling on a continuous stream without sound carries over.
        live.stream_since = live
            .tail
            .last_audible()
            .map_or(live.stream_since, |heard| heard.max(live.stream_since));
        let ready_at = replacement.ready_at.unwrap_or(now);
        live.main = Main {
            session: replacement.session,
            ready_at,
            deadline: ready_at + policy.assumed_lifetime,
        };
        live.tail = Tail::default();
        live.replacement = None;
        let mut drain = Drain::new(
            replaced,
            now,
            replaced_deadline,
            policy,
            in_pause,
            last_sent,
        );
        drain.feeding = feeding;
        live.drain = Some(drain);
    }

    /// Whether the main session's stream may end at `now`: after the
    /// speech tail once the translation is quiet, or, sending continuously,
    /// after [`Policy::continuous_idle`] without speech once it is quiet.
    fn stream_over(&self, live: &Live, now: Timestamp) -> bool {
        if self.sends_continuously() {
            return self
                .quiet_for(now)
                .is_some_and(|quiet| live.tail.is_over_after(&self.policy, quiet, now));
        }
        live.tail.is_over(&self.policy, &self.speech, now)
    }

    /// Whether a continuous stream has had no translated sound for
    /// [`Policy::continuous_silence_max`] (since it began, or the last
    /// sound).
    fn continuous_silent(&self, live: &Live, now: Timestamp) -> bool {
        let since = live
            .tail
            .last_audible()
            .map_or(live.stream_since, |heard| heard.max(live.stream_since));
        now.saturating_duration_since(since) >= self.policy.continuous_silence_max
    }

    /// The main session ended on its own.
    pub(super) fn main_lost(
        &mut self,
        mut live: Live,
        reason: CloseReason,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        // The replaced session still finishing its translation is not lost
        // with its replacement: it drains to its end (closed at once if
        // the direction is blocked, see `machine_orphan.rs`).
        if let Some(mut drain) = live.drain.take() {
            // Its replacement's sound is gone with it: A's quiet is no
            // longer what holds anything back.
            drain.successor_heard = false;
            self.orphan = Some(drain);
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
                    live.stream_since = now;
                    // As in `switch`: A's held audio and tail are gone with
                    // it; in a pause, B starts with the next speech instead
                    // of being sent (and billed) the rest of A's tail.
                    live.flush_until = None;
                    if live.sending && !self.speech.is_active() && !self.sends_continuously() {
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
            // Paused, a lost session is no failure: it rests until resumed.
            _ if self.hold.is_paused() => Phase::Dormant,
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
