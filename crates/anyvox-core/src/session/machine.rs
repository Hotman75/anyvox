//! Pure transition function (state, event, instant) to (state, actions).
//!
//! [`Machine::handle`] never reads a clock and performs no I/O: the instant
//! comes with each event and every effect is returned as an [`Action`] for
//! the supervisor to execute. One machine drives one direction.

use crate::api::snapshot::OutputRoute;
use crate::ports::clock::Timestamp;
use crate::session::action::{Action, PlayRoute, SendRoute};
use crate::session::closing::Closing;
use crate::session::debounce::ConfigDebounce;
use crate::session::event::MachineEvent;
use crate::session::id::{SessionId, SessionIds};
use crate::session::policy::Policy;
use crate::session::renewal::{Drain, Replacement, Wish};
use crate::session::speech::Speech;
use crate::session::state::{BlockCause, SessionState};
use crate::session::tail::Tail;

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
    /// Since when the phase is [`Phase::Blocked`].
    blocked_since: Option<Timestamp>,
    /// A session is being opened past a quota block (see
    /// [`Policy::quota_retry`]): a new quota refusal blocks again silently.
    quota_retrying: bool,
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
    /// When audio last went to the main session (the end of its last
    /// stream); meaningful while not sending.
    last_sent: Timestamp,
    wish: Option<Wish>,
    replacement: Option<Replacement>,
    drain: Option<Drain>,
    renew_failures: u32,
    /// Held audio may still be going out until this instant (or until
    /// [`MachineEvent::HeldAudioSent`]): the stream is not ended before.
    flush_until: Option<Timestamp>,
    /// What decides when the main session's stream may end after speech.
    tail: Tail,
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
        /// When audio last went to `main`.
        last_sent: Timestamp,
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
            blocked_since: None,
            quota_retrying: false,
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

    /// Whether the held audio's flush is still awaited (see
    /// [`MachineEvent::HeldAudioSent`]).
    pub fn awaits_held_audio(&self) -> bool {
        matches!(self.phase, Phase::Live(live) if live.flush_until.is_some())
    }

    /// Whether `session` was asked to close and its end is still awaited.
    pub fn is_closing(&self, session: SessionId) -> bool {
        self.closing.contains(session)
    }

    /// Counts a session of a replaced machine, asked to close at `now`, as
    /// closing here until its end is confirmed (or the close timeout
    /// passes): new sessions wait for room. Returns the identifier it goes
    /// by from now on.
    pub fn adopt_closing(&mut self, now: Timestamp) -> SessionId {
        let session = self.ids.next_id();
        self.closing.add(session, now);
        session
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
            Phase::Warm {
                main,
                since,
                last_sent,
            } => self.warm(main, since, last_sent, event, now, &mut out),
            Phase::Blocked => self.blocked(event, now, &mut out),
        };
        if self.phase == Phase::Blocked {
            self.blocked_since.get_or_insert(now);
        } else {
            self.blocked_since = None;
        }
        self.publish(now, &mut out);
        out
    }
}

#[path = "machine_idle.rs"]
mod idle;

#[path = "machine_live.rs"]
mod live;

#[path = "machine_renewal.rs"]
mod renewal;

#[path = "machine_block.rs"]
mod block;

#[path = "machine_publish.rs"]
mod publish;

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
