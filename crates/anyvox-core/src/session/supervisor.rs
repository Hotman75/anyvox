//! Executes state machine actions against the translation port.
//!
//! The supervisor is thin: it feeds the [`Machine`] with user, speech and
//! session events stamped by the [`Clock`], opens and closes sessions on its
//! behalf, takes the shared [`RenewalGate`] slot, and orders translated
//! audio during renewals. It never blocks and owns no thread: the caller
//! calls [`Supervisor::poll`] on its cadence (and when the notify fires),
//! then reads [`Supervisor::next_output`].
//!
//! Outgoing audio is not handled here: the uplink sends to
//! [`Supervisor::sender`] following [`Supervisor::route`]. Call the uplink
//! for a block before polling the supervisor for that block, so the last
//! chunk of the speech tail is sent before the stream is ended, and call
//! [`Supervisor::held_audio_sent`] whenever the uplink's send queue is
//! empty while sending, so a session that became ready after the end of
//! speech gets the held audio before its stream is ended.
//!
//! A closed session stays listed (and polled) until it reports its end, so
//! sessions still closing count towards the sessions open at once.

use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;

use crate::api::snapshot::OutputRoute;
use crate::audio::format::{DOWNLINK_SAMPLE_RATE, samples_in};
use crate::error::ErrorCode;
use crate::metrics::usage::TokenUsage;
use crate::ports::clock::Clock;
use crate::ports::notify::Notify;
use crate::ports::translation::{
    SendError, SessionConfig, SessionEvent, SessionPair, SessionTx, TranslationConnector,
};
use crate::session::action::{Action, SendRoute};
use crate::session::close_reason::CloseReason;
use crate::session::event::MachineEvent;
use crate::session::gate::{RenewalGate, RenewalSlot};
use crate::session::id::SessionId;
use crate::session::machine::Machine;
use crate::session::playback::{Playback, is_audible};
use crate::session::policy::Policy;
use crate::session::state::{BlockCause, SessionState};

/// Something the engine has to pass on (interface, playback, usage).
#[derive(Clone, PartialEq, Eq)]
pub enum SupervisorOutput {
    /// The direction's state changed.
    StateChanged(SessionState),
    /// What the direction plays out changed.
    OutputChanged(OutputRoute),
    /// An error to show.
    Error(ErrorCode),
    /// Translated audio to play, PCM16 mono at 24 kHz, in playing order.
    Translated(Vec<i16>),
    /// Tokens reported since the previous usage output.
    Usage(TokenUsage),
}

impl fmt::Debug for SupervisorOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StateChanged(state) => f.debug_tuple("StateChanged").field(state).finish(),
            Self::OutputChanged(route) => f.debug_tuple("OutputChanged").field(route).finish(),
            Self::Error(code) => f.debug_tuple("Error").field(code).finish(),
            Self::Translated(samples) => f
                .debug_struct("Translated")
                .field("samples", &samples.len())
                .finish(),
            Self::Usage(usage) => f.debug_tuple("Usage").field(usage).finish(),
        }
    }
}

/// An open session and the usage it last reported.
struct OpenSession {
    id: SessionId,
    pair: SessionPair,
    usage: TokenUsage,
    /// Asked to close; kept until its end is reported.
    closing: bool,
    /// The end of the audio stream was refused by a full queue: retried on
    /// every poll until taken.
    end_pending: bool,
}

/// Use of the shared renewal slot.
enum SlotUse {
    None,
    Waiting,
    /// Kept only for its release on drop.
    Held {
        _slot: RenewalSlot,
    },
}

/// Drives one direction's sessions.
pub struct Supervisor {
    machine: Machine,
    connector: Arc<dyn TranslationConnector>,
    clock: Arc<dyn Clock>,
    gate: RenewalGate,
    config: SessionConfig,
    notify: Notify,
    sessions: Vec<OpenSession>,
    slot: SlotUse,
    playback: Playback,
    outputs: VecDeque<SupervisorOutput>,
    state: SessionState,
}

impl Supervisor {
    /// A supervisor in [`SessionState::Off`]. `gate` is shared with the
    /// other direction; `notify` is registered on every session opened.
    pub fn new(
        connector: Arc<dyn TranslationConnector>,
        clock: Arc<dyn Clock>,
        gate: RenewalGate,
        config: SessionConfig,
        policy: Policy,
        notify: Notify,
    ) -> Self {
        let pending_max = samples_in(DOWNLINK_SAMPLE_RATE, policy.pending_output_max);
        Self {
            machine: Machine::new(policy),
            connector,
            clock,
            gate,
            config,
            notify,
            sessions: Vec::new(),
            slot: SlotUse::None,
            playback: Playback::new(pending_max, policy.audible_floor),
            outputs: VecDeque::new(),
            state: SessionState::Off,
        }
    }

    /// Switches translation on.
    pub fn enable(&mut self) {
        self.run(MachineEvent::Enable);
    }

    /// Switches translation off (the session is kept warm for a while).
    pub fn disable(&mut self) {
        self.run(MachineEvent::Disable);
    }

    /// Speech detection reported the start of speech.
    pub fn speech_started(&mut self) {
        self.run(MachineEvent::SpeechStarted);
    }

    /// Speech detection reported the end of speech.
    pub fn speech_ended(&mut self) {
        self.run(MachineEvent::SpeechEnded);
    }

    /// Sets the configuration of sessions opened from now on; if it changed,
    /// the current session is replaced without a gap.
    pub fn set_config(&mut self, config: SessionConfig) {
        if config != self.config {
            self.config = config;
            self.run(MachineEvent::ConfigChanged);
        }
    }

    /// Stops translating for a cause the user must resolve.
    pub fn block(&mut self, cause: BlockCause) {
        self.run(MachineEvent::Block(cause));
    }

    /// The cause of the block was resolved.
    pub fn unblock(&mut self) {
        self.run(MachineEvent::Unblock);
    }

    /// The uplink's send queue is empty while sending: every chunk held
    /// while the session opened has been handed to it.
    pub fn held_audio_sent(&mut self) {
        self.run(MachineEvent::HeldAudioSent);
    }

    /// Reads session events, retries the renewal slot and checks timers.
    pub fn poll(&mut self) {
        if matches!(self.slot, SlotUse::Waiting)
            && let Some(slot) = self.gate.try_acquire()
        {
            self.slot = SlotUse::Held { _slot: slot };
            self.run(MachineEvent::RenewalSlotGranted);
        }
        for session in self.sessions.iter_mut().filter(|s| s.end_pending) {
            session.end_pending = session.pair.tx.end_audio_stream() == Err(SendError::Full);
        }
        let ids: Vec<SessionId> = self.sessions.iter().map(|s| s.id).collect();
        for id in ids {
            // Closing sessions are read too, until they report their end.
            while let Some(event) = self
                .sessions
                .iter_mut()
                .find(|s| s.id == id)
                .and_then(|s| s.pair.rx.try_recv())
            {
                self.on_session_event(id, event);
            }
        }
        self.run(MachineEvent::Tick);
    }

    /// Next output to pass on, oldest first.
    pub fn next_output(&mut self) -> Option<SupervisorOutput> {
        self.outputs.pop_front()
    }

    /// Where outgoing audio goes now.
    pub fn route(&self) -> SendRoute {
        self.machine.route()
    }

    /// Sending half of the session outgoing audio goes to, if any.
    pub fn sender(&mut self) -> Option<&mut dyn SessionTx> {
        let SendRoute::Send(id) = self.machine.route() else {
            return None;
        };
        let session = self.session_mut(id)?;
        Some(session.pair.tx.as_mut())
    }

    /// Current state.
    pub fn state(&self) -> SessionState {
        self.machine.state()
    }

    /// What the direction plays out now.
    pub fn output(&self) -> OutputRoute {
        self.machine.output()
    }

    /// Sessions currently open (opening included, closing excluded).
    pub fn open_sessions(&self) -> usize {
        self.sessions.iter().filter(|s| !s.closing).count()
    }

    /// Sessions asked to close whose end is not reported yet.
    pub fn closing_sessions(&self) -> usize {
        self.sessions.iter().filter(|s| s.closing).count()
    }

    fn on_session_event(&mut self, id: SessionId, event: SessionEvent) {
        match event {
            SessionEvent::Ready => self.run(MachineEvent::SessionReady(id)),
            SessionEvent::Audio(samples) => {
                if is_audible(&samples, self.machine.policy().audible_floor) {
                    self.run(MachineEvent::AudibleOutput(id));
                }
                if let Some(samples) = self.playback.accept(id, samples) {
                    self.outputs
                        .push_back(SupervisorOutput::Translated(samples));
                }
            }
            SessionEvent::GoAway { time_left } => self.run(MachineEvent::GoAway(id, time_left)),
            SessionEvent::Usage(totals) => {
                if let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) {
                    let delta = TokenUsage {
                        input_tokens: totals
                            .input_tokens
                            .saturating_sub(session.usage.input_tokens),
                        output_tokens: totals
                            .output_tokens
                            .saturating_sub(session.usage.output_tokens),
                    };
                    session.usage = totals;
                    if delta != TokenUsage::default() {
                        self.outputs.push_back(SupervisorOutput::Usage(delta));
                    }
                }
            }
            SessionEvent::Closed(reason) => {
                self.sessions.retain(|s| s.id != id);
                self.run(MachineEvent::SessionClosed(id, reason));
            }
        }
    }

    /// Feeds `event` and everything it leads to into the machine.
    fn run(&mut self, event: MachineEvent) {
        let mut events = VecDeque::from([event]);
        while let Some(event) = events.pop_front() {
            let now = self.clock.now();
            for action in self.machine.handle(event, now) {
                if let Some(follow_up) = self.execute(action) {
                    events.push_back(follow_up);
                }
            }
        }
        // Closing sessions the machine gave up waiting for are dropped.
        let machine = &self.machine;
        self.sessions
            .retain(|s| !s.closing || machine.is_closing(s.id));
        let state = self.machine.state();
        if state != self.state {
            self.state = state;
            self.outputs
                .push_back(SupervisorOutput::StateChanged(state));
        }
    }

    fn execute(&mut self, action: Action) -> Option<MachineEvent> {
        match action {
            Action::Open(id) => {
                let mut pair = self.connector.open(&self.config);
                pair.rx.set_notify(self.notify.clone());
                self.sessions.push(OpenSession {
                    id,
                    pair,
                    usage: TokenUsage::default(),
                    closing: false,
                    end_pending: false,
                });
            }
            Action::Close(id) => match self.session_mut(id) {
                Some(session) => {
                    session.closing = true;
                    session.pair.tx.close();
                }
                // Already gone: its closure is confirmed at once.
                None => return Some(MachineEvent::SessionClosed(id, CloseReason::Local)),
            },
            Action::EndAudioStream(id) => {
                if let Some(session) = self.session_mut(id) {
                    // A full queue keeps the end for later; any other refusal
                    // means the session is already gone.
                    session.end_pending =
                        session.pair.tx.end_audio_stream() == Err(SendError::Full);
                }
            }
            Action::Route(_) => {}
            Action::Play(route) => {
                for samples in self.playback.set_route(route) {
                    self.outputs
                        .push_back(SupervisorOutput::Translated(samples));
                }
            }
            Action::Output(route) => self
                .outputs
                .push_back(SupervisorOutput::OutputChanged(route)),
            Action::ReportError(code) => self.outputs.push_back(SupervisorOutput::Error(code)),
            Action::RequestRenewalSlot => match self.gate.try_acquire() {
                Some(slot) => {
                    self.slot = SlotUse::Held { _slot: slot };
                    return Some(MachineEvent::RenewalSlotGranted);
                }
                None => self.slot = SlotUse::Waiting,
            },
            Action::ReleaseRenewalSlot => self.slot = SlotUse::None,
        }
        None
    }

    /// The session `id`, unless it is closing.
    fn session_mut(&mut self, id: SessionId) -> Option<&mut OpenSession> {
        self.sessions.iter_mut().find(|s| s.id == id && !s.closing)
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        for session in self.sessions.iter_mut().filter(|s| !s.closing) {
            session.pair.tx.close();
        }
    }
}

impl fmt::Debug for Supervisor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Supervisor")
            .field("state", &self.machine.state())
            .field("sessions", &self.open_sessions())
            .field("closing", &self.closing_sessions())
            .field("slot_held", &matches!(self.slot, SlotUse::Held { .. }))
            .finish()
    }
}
