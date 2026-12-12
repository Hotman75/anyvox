//! Pure transition function (state, event, instant) to (state, actions).
//!
//! [`Machine::handle`] never reads a clock and performs no I/O: the instant
//! comes with each event and every effect is returned as an [`Action`] for
//! the supervisor to execute. One machine drives one direction.

use crate::api::snapshot::OutputRoute;
use crate::ports::clock::Timestamp;
use crate::session::action::{Action, PlayRoute, SendRoute};
use crate::session::close_reason::CloseReason;
use crate::session::closing::Closing;
use crate::session::debounce::ConfigDebounce;
use crate::session::event::MachineEvent;
use crate::session::id::{SessionId, SessionIds};
use crate::session::policy::Policy;
use crate::session::renewal::{Drain, RenewReason, Replacement, Wish};
use crate::session::speech::Speech;
use crate::session::state::{BlockCause, SessionState};

/// State machine of one direction's translation sessions.
#[derive(Clone, Debug)]
pub struct Machine {
    policy: Policy,
    phase: Phase,
    speech: Speech,
    ids: SessionIds,
    /// Consecutive failures to open a session, reset when one is ready.
    failures: u32,
    /// Since when the direction waits for a session (drives the silence
    /// then original voice played meanwhile).
    waiting_since: Option<Timestamp>,
    slot: Slot,
    route: SendRoute,
    play: PlayRoute,
    output: OutputRoute,
    /// Why translation is blocked, kept whatever the phase (even while
    /// switched off) until an explicit [`MachineEvent::Unblock`].
    block: Option<BlockCause>,
    /// Sessions asked to close, still counted as open until confirmed.
    closing: Closing,
    /// Configuration change waiting for a burst of changes to settle.
    config: ConfigDebounce,
}

/// Use of the renewal slot shared by both directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Free,
    Requested,
    Held,
}

/// The session carrying the direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Main {
    session: SessionId,
    ready_at: Timestamp,
    deadline: Timestamp,
}

/// An open, ready session: `Streaming`, `Idle` or `Renewing`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Live {
    main: Main,
    sending: bool,
    idle_since: Timestamp,
    wish: Option<Wish>,
    replacement: Option<Replacement>,
    drain: Option<Drain>,
    renew_failures: u32,
    /// Held audio may still be going out until this instant (or until
    /// [`MachineEvent::HeldAudioSent`]): the stream is not ended before.
    flush_until: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Off,
    Dormant,
    /// A session is wanted, but sessions still closing leave no room for
    /// it without the shared slot: audio is held meanwhile.
    AwaitingRoom,
    Connecting {
        session: SessionId,
        opened_at: Timestamp,
    },
    Backoff {
        until: Timestamp,
    },
    Live(Live),
    Warm {
        main: Main,
        since: Timestamp,
    },
    /// The cause is kept in the `block` field.
    Blocked,
}

impl Machine {
    /// A machine in [`SessionState::Off`].
    pub fn new(policy: Policy) -> Self {
        Self {
            policy,
            phase: Phase::Off,
            speech: Speech::default(),
            ids: SessionIds::default(),
            failures: 0,
            waiting_since: None,
            slot: Slot::Free,
            route: SendRoute::Discard,
            play: PlayRoute::default(),
            output: OutputRoute::Original,
            block: None,
            closing: Closing::default(),
            config: ConfigDebounce::default(),
        }
    }

    /// Thresholds in use.
    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    /// Current state, as shown to the interface.
    pub fn state(&self) -> SessionState {
        match self.phase {
            Phase::Off => SessionState::Off,
            Phase::Dormant => SessionState::Dormant,
            Phase::AwaitingRoom | Phase::Connecting { .. } => SessionState::Connecting,
            Phase::Backoff { .. } => SessionState::Backoff,
            Phase::Live(live) if live.replacement.is_some() => SessionState::Renewing,
            Phase::Live(live) if live.sending => SessionState::Streaming,
            Phase::Live(_) => SessionState::Idle,
            Phase::Warm { .. } => SessionState::Warm,
            Phase::Blocked => self.block.map_or(SessionState::Off, SessionState::Blocked),
        }
    }

    /// Cause of the block kept until [`MachineEvent::Unblock`], switched
    /// off included.
    pub fn block_cause(&self) -> Option<BlockCause> {
        self.block
    }

    /// Sessions of this direction open, opening or closing.
    pub fn sessions_in_use(&self) -> usize {
        let active = match self.phase {
            Phase::Connecting { .. } | Phase::Warm { .. } => 1,
            Phase::Live(live) => {
                1 + usize::from(live.replacement.is_some()) + usize::from(live.drain.is_some())
            }
            _ => 0,
        };
        active + self.closing.len()
    }

    /// Whether `session` was asked to close and its end is still awaited.
    pub fn is_closing(&self, session: SessionId) -> bool {
        self.closing.contains(session)
    }

    /// Where outgoing audio goes.
    pub fn route(&self) -> SendRoute {
        self.route
    }

    /// Whose translated audio is played.
    pub fn play(&self) -> PlayRoute {
        self.play
    }

    /// What the direction plays out.
    pub fn output(&self) -> OutputRoute {
        self.output
    }

    /// Applies `event`, which happened at `now`, and returns the actions to
    /// execute in order.
    pub fn handle(&mut self, event: MachineEvent, now: Timestamp) -> Vec<Action> {
        let mut out = Vec::new();
        let mut event = event;
        match event {
            MachineEvent::SpeechStarted => self.speech.start(),
            MachineEvent::SpeechEnded => self.speech.end(now),
            MachineEvent::RenewalSlotGranted => {
                if self.slot == Slot::Requested {
                    self.slot = Slot::Held;
                } else {
                    out.push(Action::ReleaseRenewalSlot);
                }
            }
            MachineEvent::Unblock => self.block = None,
            MachineEvent::ConfigChanged => {
                // Applied once the burst settles, in place of a tick.
                self.config.changed(now, self.policy.config_debounce);
                event = MachineEvent::Tick;
            }
            MachineEvent::SessionClosed(id, _) if self.closing.confirm(id) => {
                // Only confirms a closure asked for: frees room.
                event = MachineEvent::Tick;
            }
            _ => {}
        }
        self.closing.expire(now, self.policy.close_timeout);
        if event == MachineEvent::Tick && self.config.take_due(now) {
            event = MachineEvent::ConfigChanged;
        }
        self.phase = match self.phase {
            Phase::Off => self.off(event, now, &mut out),
            Phase::Dormant => self.dormant(event, now, &mut out),
            Phase::AwaitingRoom => self.awaiting_room(event, now, &mut out),
            Phase::Connecting { session, opened_at } => {
                self.connecting(session, opened_at, event, now, &mut out)
            }
            Phase::Backoff { until } => self.backoff(until, event, now, &mut out),
            Phase::Live(live) => self.live(live, event, now, &mut out),
            Phase::Warm { main, since } => self.warm(main, since, event, now, &mut out),
            Phase::Blocked => self.blocked(event, now, &mut out),
        };
        self.publish(now, &mut out);
        out
    }

    fn off(&mut self, event: MachineEvent, now: Timestamp, out: &mut Vec<Action>) -> Phase {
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

    fn dormant(&mut self, event: MachineEvent, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        match event {
            MachineEvent::Disable => Phase::Off,
            MachineEvent::Block(cause) => self.blocked_by(cause, out),
            MachineEvent::SpeechStarted => self.connect(now, out),
            _ => Phase::Dormant,
        }
    }

    fn awaiting_room(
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

    fn connecting(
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
                    wish: None,
                    replacement: None,
                    drain: None,
                    renew_failures: 0,
                    flush_until: Some(now + self.policy.flush_max),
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

    fn backoff(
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

    fn live(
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
            MachineEvent::SpeechStarted => live.sending = true,
            MachineEvent::HeldAudioSent => live.flush_until = None,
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
                if live.replacement.is_none() && live.drain.is_none() {
                    live.wish = Some(Wish::merge(live.wish, RenewReason::GoAway, now));
                }
            }
            MachineEvent::AudibleOutput(id) => {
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

    fn warm(
        &mut self,
        mut main: Main,
        since: Timestamp,
        event: MachineEvent,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) -> Phase {
        match event {
            MachineEvent::Enable => {
                let live = Live {
                    main,
                    sending: self.speech.is_active(),
                    idle_since: now,
                    wish: None,
                    replacement: None,
                    drain: None,
                    renew_failures: 0,
                    flush_until: None,
                };
                self.progress(live, now, out)
            }
            MachineEvent::SessionClosed(id, _) if id == main.session => Phase::Off,
            MachineEvent::GoAway(id, time_left) if id == main.session => {
                main.deadline = main.deadline.min(now + time_left);
                Phase::Warm { main, since }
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
            _ => Phase::Warm { main, since },
        }
    }

    fn blocked(&mut self, event: MachineEvent, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        match event {
            // The cause is kept: switching back on returns here.
            MachineEvent::Disable => Phase::Off,
            MachineEvent::Unblock if self.speech.is_active() => self.connect(now, out),
            MachineEvent::Unblock => Phase::Dormant,
            MachineEvent::Block(cause) if self.block != Some(cause) => self.blocked_by(cause, out),
            _ => Phase::Blocked,
        }
    }

    /// Timers and renewal steps of a live session, after any event.
    fn progress(&mut self, mut live: Live, now: Timestamp, out: &mut Vec<Action>) -> Phase {
        let policy = self.policy;
        let flushing = live.flush_until.is_some_and(|until| now < until);
        if live.sending && !flushing && !self.speech.within_tail(now, policy.speech_tail) {
            out.push(Action::EndAudioStream(live.main.session));
            live.sending = false;
            live.idle_since = now;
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
            && replacement.switch_due(&policy, &self.speech, now, live.main.deadline)
        {
            Self::switch(&mut live, replacement, &policy, now, out);
        }
        let busy = live.replacement.is_some() || live.drain.is_some();
        if !busy && !live.sending && now >= live.idle_since + policy.idle_close {
            self.close(live.main.session, now, out);
            return Phase::Dormant;
        }
        Phase::Live(live)
    }

    /// Outgoing audio moves from A to the ready replacement B; A drains.
    fn switch(
        live: &mut Live,
        replacement: Replacement,
        policy: &Policy,
        now: Timestamp,
        out: &mut Vec<Action>,
    ) {
        let replaced = live.main.session;
        if live.sending {
            out.push(Action::EndAudioStream(replaced));
        }
        let ready_at = replacement.ready_at.unwrap_or(now);
        live.main = Main {
            session: replacement.session,
            ready_at,
            deadline: ready_at + policy.assumed_lifetime,
        };
        live.replacement = None;
        live.drain = Some(Drain::new(replaced, now));
    }

    /// The main session ended on its own.
    fn main_lost(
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
            CloseReason::Network | CloseReason::Protocol => {
                Self::report(reason, out);
                self.enter_backoff(now)
            }
            _ if self.wants_session(now) => self.connect(now, out),
            _ => Phase::Dormant,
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

    fn retry_replacement_later(&mut self, live: &mut Live, reason: RenewReason, now: Timestamp) {
        live.renew_failures = live.renew_failures.saturating_add(1);
        let reason = live.wish.map_or(reason, |wish| wish.reason.max(reason));
        live.wish = Some(Wish {
            reason,
            not_before: now + self.policy.backoff.delay(live.renew_failures),
        });
    }

    fn warm_from(&mut self, live: Live, now: Timestamp, out: &mut Vec<Action>) -> Phase {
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
    fn close(&mut self, session: SessionId, now: Timestamp, out: &mut Vec<Action>) {
        out.push(Action::Close(session));
        self.closing.add(session, now);
    }

    /// Opens a main session, or waits for room if sessions still closing
    /// would exceed this direction's share.
    fn connect(&mut self, now: Timestamp, out: &mut Vec<Action>) -> Phase {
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

    fn enter_backoff(&mut self, now: Timestamp) -> Phase {
        self.failures = self.failures.saturating_add(1);
        self.waiting_since.get_or_insert(now);
        Phase::Backoff {
            until: now + self.policy.backoff.delay(self.failures),
        }
    }

    fn blocked_by(&mut self, cause: BlockCause, out: &mut Vec<Action>) -> Phase {
        self.failures = 0;
        self.latch(cause, out);
        Phase::Blocked
    }

    /// Records the cause of a block, until [`MachineEvent::Unblock`].
    fn latch(&mut self, cause: BlockCause, out: &mut Vec<Action>) {
        self.block = Some(cause);
        out.push(Action::ReportError(cause.error_code()));
    }

    fn report(reason: CloseReason, out: &mut Vec<Action>) {
        if let Some(code) = reason.error_code() {
            out.push(Action::ReportError(code));
        }
    }

    /// Whether speech still needs a session (in progress or within its tail).
    fn wants_session(&self, now: Timestamp) -> bool {
        self.speech.within_tail(now, self.policy.speech_tail)
    }

    /// Emits route, playback, output and slot changes after a transition.
    fn publish(&mut self, now: Timestamp, out: &mut Vec<Action>) {
        if !self.waits_for_session() {
            self.waiting_since = None;
        }
        self.settle_slot(now, out);

        let route = match self.phase {
            _ if self.waits_for_session() => SendRoute::Hold,
            Phase::Live(live) if live.sending => SendRoute::Send(live.main.session),
            _ => SendRoute::Discard,
        };
        self.set_route(route, out);

        let play = match self.phase {
            Phase::Live(live) => match live.drain {
                Some(drain) => PlayRoute {
                    current: Some(drain.session),
                    next: Some(live.main.session),
                },
                None => PlayRoute {
                    current: Some(live.main.session),
                    next: None,
                },
            },
            _ => PlayRoute::default(),
        };
        if play != self.play {
            self.play = play;
            out.push(Action::Play(play));
        }

        let output = match self.phase {
            Phase::Off | Phase::Warm { .. } | Phase::Blocked => OutputRoute::Original,
            Phase::Dormant => OutputRoute::Silence,
            Phase::AwaitingRoom | Phase::Connecting { .. } | Phase::Backoff { .. } => {
                let since = self.waiting_since.unwrap_or(now);
                if now >= since + self.policy.connect_silence {
                    OutputRoute::Original
                } else {
                    OutputRoute::Silence
                }
            }
            Phase::Live(_) => OutputRoute::Translation,
        };
        if output != self.output {
            self.output = output;
            out.push(Action::Output(output));
        }
    }

    /// Whether the direction waits for a session (audio is held).
    fn waits_for_session(&self) -> bool {
        matches!(
            self.phase,
            Phase::AwaitingRoom | Phase::Connecting { .. } | Phase::Backoff { .. }
        )
    }

    /// Requests, keeps or gives back the shared renewal slot as needed: it
    /// is held while the direction uses more than one session (closing
    /// ones included), and wanted for a renewal or a session awaiting room.
    fn settle_slot(&mut self, now: Timestamp, out: &mut Vec<Action>) {
        let holding = self.sessions_in_use() > 1;
        let wanting = match self.phase {
            Phase::Live(live) => live.wish.is_some_and(|wish| now >= wish.not_before),
            Phase::AwaitingRoom => true,
            _ => false,
        };
        match self.slot {
            Slot::Free if wanting || holding => {
                self.slot = Slot::Requested;
                out.push(Action::RequestRenewalSlot);
            }
            Slot::Requested | Slot::Held if !wanting && !holding => {
                self.slot = Slot::Free;
                out.push(Action::ReleaseRenewalSlot);
            }
            _ => {}
        }
    }

    fn set_route(&mut self, route: SendRoute, out: &mut Vec<Action>) {
        if route != self.route {
            self.route = route;
            out.push(Action::Route(route));
        }
    }
}

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
