//! Transitions of [`Machine`] while no session is live: switched off,
//! dormant, waiting for room, connecting and backing off, and the opening
//! of a main session.

use std::time::Duration;

use super::{Live, Machine, Main, Phase, Slot};
use crate::pipeline::send_gating::SendGating;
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
            MachineEvent::Enable
                if !self.hold.is_paused()
                    && (self.speech.is_active() || self.sends_continuously()) =>
            {
                self.connect(now, out)
            }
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
            // Continuous sending chosen while on.
            _ if self.continuous_wanted(now) => self.connect(now, out),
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
                // Paused, it waits for the next speech after the pause; so
                // does it if resumed while opening (nothing was held), unless
                // sending continuously.
                let paused = self.hold.is_paused();
                let flush = !paused && !self.hold.quiet_opening();
                let sending = flush || (!paused && self.sends_continuously());
                if sending {
                    self.set_route(SendRoute::Send(session), out);
                }
                let live = Live {
                    main: Main {
                        session,
                        ready_at: now,
                        deadline: now + self.policy.assumed_lifetime,
                    },
                    sending,
                    idle_since: now,
                    last_sent: now,
                    wish: None,
                    replacement: None,
                    drain: None,
                    renew_failures: 0,
                    flush_until: flush.then(|| now + self.policy.flush_max),
                    tail: Tail::default(),
                    stream_since: now,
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

    /// Opening a main session failed. Paused, the direction rests without
    /// an error nor a failure counted: the next speech after the resume
    /// tries again.
    fn open_failed(&mut self, reason: CloseReason, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        if let Some(cause) = reason.block_cause() {
            return self.blocked_by(cause, out);
        }
        if self.hold.is_paused() {
            return Phase::Dormant;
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
    /// second one only with the shared slot; closing sessions count, and
    /// so does a replaced session still draining (see `machine_orphan.rs`).
    fn has_room(&self) -> bool {
        let busy = self.closing.len() + usize::from(self.orphan.is_some());
        busy < 1 + usize::from(self.slot == Slot::Held)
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

    /// Whether speech still needs a session (in progress or within its
    /// tail, or within the continuous idle time); never while paused.
    pub(super) fn wants_session(&self, now: Timestamp) -> bool {
        !self.hold.is_paused()
            && (self.speech.within_tail(now, self.policy.speech_tail)
                || self.continuous_wanted(now))
    }

    /// Whether audio is sent continuously (the "listen" mode).
    pub(super) fn is_continuous(&self) -> bool {
        self.gating == SendGating::Continuous
    }

    /// Whether the stream follows the continuous rules now: continuous
    /// sending chosen and not stopped by its ceiling (see
    /// [`Policy::continuous_silence_max`]); stopped, speech opens and ends
    /// streams as when sending speech only.
    ///
    /// [`Policy::continuous_silence_max`]: crate::session::policy::Policy::continuous_silence_max
    pub(super) fn sends_continuously(&self) -> bool {
        self.is_continuous() && self.continuous_capped.is_none()
    }

    /// Continuous sending stopped by its ceiling resumes once a speech
    /// begun since is translated with sound (`session`, the main session,
    /// produced audible output at `now`); the ceiling then counts again
    /// from `now`. Detections without translation (music) never resume it.
    pub(super) fn rearm_continuous(&mut self, session: SessionId, now: Timestamp) {
        let Some(capped_at) = self.continuous_capped else {
            return;
        };
        if !self.speech_since.is_some_and(|since| since >= capped_at) {
            return;
        }
        if let Phase::Live(live) = &mut self.phase
            && live.main.session == session
        {
            self.continuous_capped = None;
            live.stream_since = now;
        }
    }

    /// How long nobody has spoken at `now`, counted from the end of speech
    /// or the switch on, whichever is later; `None` while speaking.
    pub(super) fn quiet_for(&self, now: Timestamp) -> Option<Duration> {
        let pause = self.speech.paused_for(now)?;
        let since_on = self
            .enabled_at
            .map_or(Duration::MAX, |at| now.saturating_duration_since(at));
        Some(pause.min(since_on))
    }

    /// Whether continuous sending still wants a session: on, not stopped
    /// for a long time without translated sound (see
    /// [`Policy::continuous_silence_max`]), and somebody spoke (or
    /// translation was switched on) less than [`Policy::continuous_idle`]
    /// ago. Never while paused.
    ///
    /// [`Policy::continuous_idle`]: crate::session::policy::Policy::continuous_idle
    /// [`Policy::continuous_silence_max`]: crate::session::policy::Policy::continuous_silence_max
    pub(super) fn continuous_wanted(&self, now: Timestamp) -> bool {
        self.sends_continuously()
            && !self.hold.is_paused()
            && self.enabled_at.is_some()
            && self
                .quiet_for(now)
                .is_none_or(|quiet| quiet < self.policy.continuous_idle)
    }
}
