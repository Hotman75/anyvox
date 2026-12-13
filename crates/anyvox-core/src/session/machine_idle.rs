//! Transitions of [`Machine`] while no session is live: switched off,
//! dormant, waiting for room, connecting and backing off, and the opening
//! of a main session.

use super::{Live, Machine, Main, Phase, Slot};
use crate::ports::clock::Timestamp;
use crate::session::action::{Action, SendRoute};
use crate::session::close_reason::CloseReason;
use crate::session::event::MachineEvent;
use crate::session::id::SessionId;
use crate::session::tail::Tail;

impl Machine {
    pub(super) fn off(
        &mut self,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        self.failures = 0;
        match event {
            MachineEvent::Enable if self.block.is_some() => Phase::Blocked,
            MachineEvent::Enable if self.speech.is_active() => self.connect(now, out),
            MachineEvent::Enable => Phase::Dormant,
            MachineEvent::Block(cause) => {
                self.latch(cause, out);
                Phase::Off
            }
            _ => Phase::Off,
        }
    }

    pub(super) fn dormant(
        &mut self,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Disable => Phase::Off,
            MachineEvent::Block(cause) => self.blocked_by(cause, out),
            MachineEvent::SpeechStarted => self.connect(now, out),
            _ => Phase::Dormant,
        }
    }

    pub(super) fn awaiting_room(
        &mut self,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Disable => Phase::Off,
            MachineEvent::Block(cause) => self.blocked_by(cause, out),
            _ if self.has_room() => self.open_main(now, out),
            _ => Phase::AwaitingRoom,
        }
    }

    pub(super) fn connecting(
        &mut self,
        session: SessionId,
        opened_at: Timestamp,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Disable => {
                self.close(session, now, out);
                Phase::Off
            }
            MachineEvent::Block(cause) => {
                self.close(session, now, out);
                self.blocked_by(cause, out)
            }
            MachineEvent::ConfigChanged => {
                self.close(session, now, out);
                self.connect(now, out)
            }
            MachineEvent::SessionReady(id) if id == session => {
                self.failures = 0;
                self.quota_retrying = false;
                // Held audio goes out before the stream can be ended: the
                // stream stays open until it is all sent (`flush_until`).
                self.set_route(SendRoute::Send(session), out);
                let live = Live {
                    main: Main {
                        session,
                        ready_at: now,
                        deadline: now + self.policy.assumed_lifetime,
                    },
                    sending: true,
                    idle_since: now,
                    last_sent: now,
                    wish: None,
                    replacement: None,
                    drain: None,
                    renew_failures: 0,
                    flush_until: Some(now + self.policy.flush_max),
                    tail: Tail::default(),
                };
                self.progress(live, now, out)
            }
            MachineEvent::SessionClosed(id, reason) if id == session => {
                self.open_failed(reason, now, out)
            }
            MachineEvent::Tick if now >= opened_at + self.policy.connect_timeout => {
                self.close(session, now, out);
                self.open_failed(CloseReason::Network, now, out)
            }
            _ => Phase::Connecting { session, opened_at },
        }
    }

    pub(super) fn backoff(
        &mut self,
        until: Timestamp,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Disable => Phase::Off,
            MachineEvent::Block(cause) => self.blocked_by(cause, out),
            MachineEvent::Tick if now >= until => {
                if self.wants_session(now) {
                    self.connect(now, out)
                } else {
                    Phase::Dormant
                }
            }
            _ => Phase::Backoff { until },
        }
    }

    /// Opening a main session failed.
    fn open_failed(&mut self, reason: CloseReason, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        if let Some(cause) = reason.block_cause() {
            return self.blocked_by(cause, out);
        }
        Self::report(reason, out);
        self.enter_backoff(now)
    }

    /// Opens a main session, or waits for room if sessions still closing
    /// would exceed this direction's share.
    pub(super) fn connect(&mut self, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        self.waiting_since.get_or_insert(now);
        if self.has_room() {
            self.open_main(now, out)
        } else {
            Phase::AwaitingRoom
        }
    }

    fn open_main(&mut self, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        let session = self.ids.next_id();
        out.push(Action::Open(session));
        // Opened with the latest configuration.
        self.config.clear();
        Phase::Connecting {
            session,
            opened_at: now,
        }
    }

    /// Whether a main session may open now: one session per direction, a
    /// second one only with the shared slot; closing sessions count.
    fn has_room(&self) -> bool {
        self.closing.len() < 1 + usize::from(self.slot == Slot::Held)
    }

    pub(super) fn enter_backoff(&mut self, now: Timestamp) -> Phase {
        self.failures = self.failures.saturating_add(1);
        self.waiting_since.get_or_insert(now);
        Phase::Backoff {
            until: now + self.policy.backoff.delay(self.failures),
        }
    }

    pub(super) fn report(reason: CloseReason, out: &mut Vec<Action>) {
        if let Some(code) = reason.error_code() {
            out.push(Action::ReportError(code));
        }
    }

    /// Whether speech still needs a session (in progress or within its tail).
    pub(super) fn wants_session(&self, now: Timestamp) -> bool {
        self.speech.within_tail(now, self.policy.speech_tail)
    }
}
