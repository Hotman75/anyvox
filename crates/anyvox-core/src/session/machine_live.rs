//! Transitions of [`Machine`] with a session open: live (streaming, idle or
//! renewing), and the closing of sessions.

use super::{Live, Machine, Phase};
use crate::ports::clock::Timestamp;
use crate::session::action::Action;
use crate::session::event::MachineEvent;
use crate::session::id::SessionId;
use crate::session::renewal::{RenewReason, Wish};

impl Machine {
    pub(super) fn live(
        &mut self,
        mut live: Live,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Disable => {
                // A stop ends the session for good: kept open, it would
                // deliver the rest of the old translation once switched
                // back on.
                self.close_all(&live, now, out);
                return Phase::Off;
            }
            MachineEvent::Block(cause) => {
                self.close_all(&live, now, out);
                return self.blocked_by(cause, out);
            }
            MachineEvent::ConfigChanged => {
                // A replacement opened with the old configuration is useless.
                if let Some(replacement) = live.replacement.take() {
                    self.close(replacement.session, now, out);
                }
                live.wish = Some(Wish {
                    reason: RenewReason::Config,
                    not_before: now,
                });
            }
            MachineEvent::SpeechStarted => {
                // Speech again within the previous phrase's tail: that
                // phrase's translation may still be coming.
                let in_tail = live.sending;
                if !live.sending {
                    live.stream_since = now;
                }
                live.sending = true;
                live.tail.phrase_started(in_tail, now);
            }
            MachineEvent::HeldAudioSent => {
                if live.flush_until.take().is_some() {
                    live.tail.flushed(now);
                }
            }
            MachineEvent::SessionReady(id) => {
                if let Some(replacement) = live.replacement.as_mut()
                    && replacement.session == id
                {
                    replacement.ready_at = Some(now);
                    live.renew_failures = 0;
                }
            }
            MachineEvent::GoAway(id, time_left) if id == live.main.session => {
                live.main.deadline = live.main.deadline.min(now + time_left);
                // Wished even while a drain runs: opened once it is over,
                // the drain cut short if main's end comes too close (see
                // `progress`).
                if live.replacement.is_none() {
                    live.wish = Some(Wish::merge(live.wish, RenewReason::GoAway, now));
                }
            }
            MachineEvent::GoAway(id, time_left) => {
                if let Some(drain) = live.drain.as_mut()
                    && drain.session == id
                {
                    drain.deadline = drain.deadline.min(now + time_left);
                }
            }
            MachineEvent::AudibleOutput(id) => {
                if id == live.main.session {
                    live.tail.heard(&self.policy, now);
                }
                if let Some(drain) = live.drain.as_mut() {
                    if drain.session == id {
                        drain.heard(now);
                    } else if id == live.main.session {
                        drain.successor_heard();
                    }
                }
            }
            MachineEvent::SessionClosed(id, reason) => {
                if live.drain.is_some_and(|drain| drain.session == id) {
                    live.drain = None;
                } else if let Some(replacement) = live.replacement
                    && replacement.session == id
                {
                    live.replacement = None;
                    if let Some(cause) = reason.block_cause() {
                        self.close_all(&live, now, out);
                        return self.blocked_by(cause, out);
                    }
                    self.retry_replacement_later(&mut live, replacement.reason, now);
                } else if id == live.main.session {
                    return self.main_lost(live, reason, now, out);
                }
            }
            _ => {}
        }
        self.progress(live, now, out)
    }

    pub(super) fn close_all(&mut self, live: &Live, now: Timestamp, out: &mut Vec<Action>) {
        self.close(live.main.session, now, out);
        if let Some(replacement) = live.replacement {
            self.close(replacement.session, now, out);
        }
        if let Some(drain) = live.drain {
            self.close(drain.session, now, out);
        }
    }

    /// Asks to close `session`; it counts as open until confirmed.
    pub(super) fn close(&mut self, session: SessionId, now: Timestamp, out: &mut Vec<Action>) {
        out.push(Action::Close(session));
        self.closing.add(session, now);
    }
}
