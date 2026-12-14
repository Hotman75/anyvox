//! Transitions of [`Machine`] with a session open: live (streaming, idle or
//! renewing), kept warm once switched off, and the closing of sessions.

use super::{Live, Machine, Main, Phase};
use crate::ports::clock::Timestamp;
use crate::session::action::Action;
use crate::session::event::MachineEvent;
use crate::session::id::SessionId;
use crate::session::renewal::{RenewReason, Wish};
use crate::session::tail::Tail;

impl Machine {
    pub(super) fn live(
        &mut self,
        mut live: Live,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Disable => return self.warm_from(live, now, out),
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

    pub(super) fn warm(
        &mut self,
        mut main: Main,
        since: Timestamp,
        last_sent: Timestamp,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Enable => {
                let live = Live {
                    main,
                    // Continuous sending resumes at once, speech or not.
                    sending: self.speech.is_active() || self.sends_continuously(),
                    idle_since: now,
                    last_sent,
                    wish: None,
                    replacement: None,
                    drain: None,
                    renew_failures: 0,
                    flush_until: None,
                    tail: Tail::default(),
                    stream_since: now,
                };
                self.progress(live, now, out)
            }
            MachineEvent::SessionClosed(id, _) if id == main.session => Phase::Off,
            MachineEvent::GoAway(id, time_left) if id == main.session => {
                main.deadline = main.deadline.min(now + time_left);
                Phase::Warm {
                    main,
                    since,
                    last_sent,
                }
            }
            MachineEvent::ConfigChanged => {
                self.close(main.session, now, out);
                Phase::Off
            }
            MachineEvent::Block(cause) => {
                // Switched off: stays off, but the cause is kept and shown.
                self.close(main.session, now, out);
                self.latch(cause, out);
                Phase::Off
            }
            MachineEvent::Tick if now >= since + self.policy.warm_close => {
                self.close(main.session, now, out);
                Phase::Off
            }
            _ => Phase::Warm {
                main,
                since,
                last_sent,
            },
        }
    }

    /// Switched off by the user: the stream ends at once, with no tail.
    /// The translation still owed is not played anyway (the engine purges
    /// it on an explicit stop, and a warm session's output is never
    /// played), so silence sent to finish it would be billed for nothing.
    fn warm_from(&mut self, live: Live, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        let last_sent = if live.sending { now } else { live.last_sent };
        if live.sending {
            out.push(Action::EndAudioStream(live.main.session));
        }
        if let Some(replacement) = live.replacement {
            self.close(replacement.session, now, out);
        }
        if let Some(drain) = live.drain {
            self.close(drain.session, now, out);
        }
        Phase::Warm {
            main: live.main,
            since: now,
            last_sent,
        }
    }

    fn close_all(&mut self, live: &Live, now: Timestamp, out: &mut Vec<Action>) {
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
