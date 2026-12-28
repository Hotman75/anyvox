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
//!
//! A replaced session whose stream was open is sent silence at real time
//! on each poll while it finishes its translation (`drain_feed.rs`); the
//! machine then ends its stream and closes it.

use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;

use crate::api::snapshot::OutputRoute;
use crate::audio::format::{DOWNLINK_SAMPLE_RATE, samples_in};
use crate::audio::playback_stats::{PlaybackStats, StreamEndTally};
use crate::metrics::usage::TokenUsage;
use crate::pipeline::send_gating::SendGating;
use crate::ports::clock::Clock;
use crate::ports::notify::Notify;
use crate::ports::translation::{SessionConfig, SessionEvent, SessionTx, TranslationConnector};
use crate::session::action::SendRoute;
use crate::session::close_reason::CloseReason;
use crate::session::drain_feed::{DrainFeed, SILENCE};
use crate::session::event::MachineEvent;
use crate::session::gate::{RenewalGate, RenewalSlot};
use crate::session::id::SessionId;
use crate::session::machine::Machine;
use crate::session::open_session::OpenSession;
use crate::session::playback::{Playback, is_audible};
use crate::session::policy::Policy;
use crate::session::state::{BlockCause, SessionState};
use crate::text::gate::TextGate;

mod execute;

pub use crate::session::supervisor_output::SupervisorOutput;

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
    text: TextGate,
    outputs: VecDeque<SupervisorOutput>,
    state: SessionState,
    /// Translated blocks dropped by adapters, sessions gone included.
    dropped_received: u64,
    /// Ends of stream sent, against what was audible (counting only).
    stream_ends: StreamEndTally<SessionId>,
    /// Pace of the silence sent to a replaced session finishing.
    drain_feed: DrainFeed,
    /// Chunks of silence sent to replaced sessions finishing, not yet
    /// taken for the usage (see [`Supervisor::take_drain_chunks_sent`]).
    drain_chunks_sent: usize,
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
            text: TextGate::default(),
            outputs: VecDeque::new(),
            state: SessionState::Off,
            dropped_received: 0,
            stream_ends: StreamEndTally::default(),
            drain_feed: DrainFeed::default(),
            drain_chunks_sent: 0,
        }
    }

    /// Sends speech only (the default) or continuously (the "listen"
    /// mode): continuous, a session opens as soon as translation is on and
    /// its stream stays open through pauses (see [`Machine::set_gating`]).
    pub fn set_gating(&mut self, gating: SendGating) {
        if gating != self.machine.gating() {
            self.machine.set_gating(gating, self.clock.now());
            self.run(MachineEvent::Tick);
        }
    }

    /// Switches translation on.
    pub fn enable(&mut self) {
        self.run(MachineEvent::Enable);
    }

    /// Switches translation off: every session is closed at once, none is
    /// taken up again when switched back on.
    pub fn disable(&mut self) {
        self.run(MachineEvent::Disable);
    }

    /// Pauses translation (an aside): nothing is sent, no new translation
    /// is played, the sessions stay open until the idle closure.
    pub fn pause(&mut self) {
        self.run(MachineEvent::Pause);
    }

    /// Resumes translation after [`Supervisor::pause`].
    pub fn resume(&mut self) {
        self.run(MachineEvent::Resume);
    }

    /// Whether translation is paused.
    pub fn is_paused(&self) -> bool {
        self.machine.is_paused()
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

    /// Puts back a block carried over from a replaced supervisor: its error
    /// was already reported, so it is not reported again.
    pub fn restore_block(&mut self, cause: BlockCause) {
        let start = self.outputs.len();
        self.run(MachineEvent::Block(cause));
        let repeated = SupervisorOutput::Error(cause.error_code());
        let added: Vec<SupervisorOutput> = self.outputs.drain(start..).collect();
        self.outputs
            .extend(added.into_iter().filter(|output| *output != repeated));
    }

    /// The cause of the block was resolved.
    pub fn unblock(&mut self) {
        self.run(MachineEvent::Unblock);
    }

    /// Takes over the sessions of `previous`, the supervisor this one
    /// replaces: they are closed and count as closing here until they
    /// report their end (or the close timeout passes), so the sessions this
    /// one opens wait for room. Call it before switching this one on.
    pub fn take_over_closing(&mut self, mut previous: Supervisor) {
        let now = self.clock.now();
        for mut session in std::mem::take(&mut previous.sessions) {
            if !session.closing {
                session.close();
            }
            session.id = self.machine.adopt_closing(now);
            session.pair.rx.set_notify(self.notify.clone());
            self.sessions.push(session);
        }
    }

    /// The other direction just tried a session past a quota block: this
    /// one's next attempt waits a whole quota retry period from now.
    pub fn quota_retried_elsewhere(&mut self) {
        self.run(MachineEvent::QuotaRetriedElsewhere);
    }

    /// Whether a session is being opened past a quota block.
    pub fn is_retrying_quota(&self) -> bool {
        self.machine.is_retrying_quota()
    }

    /// Cause of the block kept until [`Supervisor::unblock`], even while
    /// translation is off.
    pub fn block_cause(&self) -> Option<BlockCause> {
        self.machine.block_cause()
    }

    /// The uplink's send queue is empty while sending: every chunk held
    /// while the session opened has been handed to it.
    pub fn held_audio_sent(&mut self) {
        self.run(MachineEvent::HeldAudioSent);
    }

    /// Whether the session still waits for the audio held while it opened
    /// ([`Supervisor::held_audio_sent`] is pointless otherwise).
    pub fn awaits_held_audio(&self) -> bool {
        self.machine.awaits_held_audio()
    }

    /// Reads session events, retries the renewal slot and checks timers.
    pub fn poll(&mut self) {
        if matches!(self.slot, SlotUse::Waiting)
            && let Some(slot) = self.gate.try_acquire()
        {
            self.slot = SlotUse::Held { _slot: slot };
            self.run(MachineEvent::RenewalSlotGranted);
        }
        // A session being closed is not sent its end: closing ends it.
        for session in self
            .sessions
            .iter_mut()
            .filter(|s| s.end_pending && !s.closing)
        {
            session.end_stream();
        }
        for session in &mut self.sessions {
            self.dropped_received = self.dropped_received.saturating_add(session.take_dropped());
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
        self.feed_drain();
    }

    /// Sends the silence due to the replaced session still finishing its
    /// translation, if any. A refused chunk is not retried: the pace goes on.
    fn feed_drain(&mut self) {
        let session = self.machine.drain_feed();
        let due = self.drain_feed.due(session, self.clock.now());
        if let Some(id) = session
            && let Some(open) = self.session_mut(id)
        {
            let mut sent = 0_usize;
            for _ in 0..due {
                if open.pair.tx.send_audio(&SILENCE).is_err() {
                    break;
                }
                sent += 1;
            }
            self.drain_chunks_sent = self.drain_chunks_sent.saturating_add(sent);
        }
    }

    /// Chunks of silence sent to replaced sessions finishing since the
    /// last call: billed like any audio sent, they count in the usage.
    pub fn take_drain_chunks_sent(&mut self) -> usize {
        std::mem::take(&mut self.drain_chunks_sent)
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

    /// Translated audio blocks lost before reaching playback so far: dropped
    /// by a session adapter whose receive queue was full, or by the renewal
    /// when the replacement's kept audio grew too large.
    pub fn dropped_translation(&self) -> u64 {
        self.dropped_received
            .saturating_add(self.playback.dropped())
    }

    /// Counters of the streams ended so far (only the stream-end fields).
    pub fn stream_end_stats(&self) -> PlaybackStats {
        self.stream_ends.counts()
    }

    fn on_session_event(&mut self, id: SessionId, event: SessionEvent) {
        match event {
            SessionEvent::Ready => self.run(MachineEvent::SessionReady(id)),
            SessionEvent::Audio(samples) => {
                // Accepted first: the machine may let this session go on
                // hearing it (end of a drain), and its sound must not be
                // dropped as coming from a session no longer played.
                let audible = is_audible(&samples, self.machine.policy().audible_floor);
                if let Some(samples) = self.playback.accept(id, samples) {
                    self.outputs
                        .push_back(SupervisorOutput::Translated(samples));
                }
                if audible {
                    self.stream_ends.heard(id, self.clock.now());
                    self.run(MachineEvent::AudibleOutput(id));
                }
            }
            SessionEvent::Text(fragment) => {
                if let Some(fragment) = self.text.accept(id, fragment) {
                    self.outputs.push_back(SupervisorOutput::Text(fragment));
                }
            }
            SessionEvent::GoAway { time_left } => self.run(MachineEvent::GoAway(id, time_left)),
            SessionEvent::Usage(totals) => {
                if let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) {
                    let delta = session.usage_delta(totals);
                    if delta != TokenUsage::default() {
                        self.outputs.push_back(SupervisorOutput::Usage(delta));
                    }
                }
            }
            SessionEvent::Closed(reason) => {
                if let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) {
                    self.dropped_received =
                        self.dropped_received.saturating_add(session.take_dropped());
                    // A replaced session cut while it drained (its
                    // deadline) says nothing of the connection.
                    if !session.closing
                        && reason != CloseReason::Local
                        && !self.machine.is_draining(id)
                    {
                        self.outputs.push_back(SupervisorOutput::Closed(reason));
                    }
                }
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

    /// The session `id`, unless it is closing.
    pub(super) fn session_mut(&mut self, id: SessionId) -> Option<&mut OpenSession> {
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
