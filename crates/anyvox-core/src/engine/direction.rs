//! Outbound direction as run by the engine: microphone stream, outbound
//! chain, session supervisor, latency and drift, virtual microphone stream.
//!
//! Per 10 ms block, in this order (see [`Supervisor`]):
//!
//! 1. detect speech in the block and pass speech changes to the supervisor;
//! 2. read the route (after the change, so the pre-roll queued on speech
//!    onset is not discarded), send to the session, mix the block; report
//!    held audio as sent when the uplink's queue is empty while sending;
//! 3. poll the supervisor and apply its outputs (translated audio, route,
//!    state, errors, usage);
//! 4. measure latency, correct drift and write the block to the cable.
//!
//! During a renewal both sessions feed one playback buffer: the supervisor
//! already releases session B's audio only after session A's, so the chain
//! needs no second buffer and the cable hears A then B.
//!
//! In the "try my voice" mode a [`WholeSentence`] sink takes the translated
//! audio instead of the chain, and the output (the headphones then) plays
//! only what it gives: never the original voice, and each sentence only
//! once it is over. While a sentence plays, nothing is sent to the service
//! and speech changes are kept from the supervisor (the microphone may hear
//! the playback); once it is over, the supervisor and the sink catch up with
//! the speech state.
//!
//! Device streams are handled in `direction_streams.rs`, the block cadence
//! (microphone blocks, or silence standing in for them) in
//! `direction_cadence.rs`, each block in `direction_block.rs`.

use std::collections::VecDeque;

use crate::api::event::EngineEvent;
use crate::api::try_voice::TryVoiceSnapshot;
use crate::audio::block::AudioBlock;
use crate::audio::drift::{DriftCompensator, DriftConfig, MAX_OUTPUT_SAMPLES};
use crate::engine::outbound_state::OutboundState;
use crate::engine::stream_slot::StreamSlot;
use crate::metrics::latency::{DEFAULT_WINDOW, LatencyTracker};
use crate::pipeline::outbound::{Outbound, OutboundConfig};
use crate::pipeline::uplink::UplinkRoute;
use crate::pipeline::whole_sentence::{WholeSentence, WholeSentenceConfig};
use crate::ports::clock::Timestamp;
use crate::ports::sink::AudioSink;
use crate::ports::source::AudioSource;
use crate::session::action::SendRoute;
use crate::session::policy::Policy;
use crate::session::state::BlockCause;
use crate::session::supervisor::Supervisor;
use crate::vad::energy::EnergyVad;

/// Outbound chain settings tied to the session policy.
pub fn outbound_config(policy: &Policy) -> OutboundConfig {
    let mut config = OutboundConfig::default();
    config.uplink.speech_tail = policy.speech_tail;
    config.downlink.audible_floor = policy.audible_floor;
    config
}

/// The outbound direction, block by block.
pub struct OutboundDirection {
    pub(super) outbound: Outbound,
    pub(super) supervisor: Option<Supervisor>,
    pub(super) source: StreamSlot<dyn AudioSource>,
    pub(super) sink: StreamSlot<dyn AudioSink>,
    pub(super) latency: LatencyTracker,
    pub(super) drift: DriftCompensator,
    /// Time already covered by processed blocks.
    pub(super) cursor: Option<Timestamp>,
    /// Since when a running microphone has delivered nothing (the time
    /// covered by its last block).
    pub(super) gap_since: Option<Timestamp>,
    /// Silence stood in for the microphone up to this instant: its blocks
    /// captured before, arriving late, are sent but not played again.
    pub(super) stood_in_until: Option<Timestamp>,
    /// Whether translation is on for this direction.
    pub(super) active: bool,
    pub(super) state: OutboundState,
    pub(super) out: AudioBlock,
    pub(super) stretched: [f32; MAX_OUTPUT_SAMPLES],
    /// Whole-sentence sink, in the "try my voice" mode only.
    pub(super) sentence: Option<WholeSentence>,
    sentence_config: WholeSentenceConfig,
    /// Whether the supervisor was last told that speech is going on.
    pub(super) relayed_speaking: bool,
}

impl OutboundDirection {
    /// A direction without session (no languages yet) nor streams.
    pub fn new(policy: &Policy) -> Self {
        Self {
            outbound: Outbound::new(Box::new(EnergyVad::default()), outbound_config(policy)),
            supervisor: None,
            source: StreamSlot::new(),
            sink: StreamSlot::new(),
            latency: LatencyTracker::new(DEFAULT_WINDOW),
            drift: DriftCompensator::new(DriftConfig::default()),
            cursor: None,
            gap_since: None,
            stood_in_until: None,
            active: false,
            state: OutboundState::new(),
            out: AudioBlock::silence(),
            stretched: [0.0; MAX_OUTPUT_SAMPLES],
            sentence: None,
            sentence_config: WholeSentenceConfig {
                audible_floor: policy.audible_floor,
                ..WholeSentenceConfig::default()
            },
            relayed_speaking: false,
        }
    }

    /// Plays whole sentences (the "try my voice" mode) or not, from `now`.
    /// Switched on during speech, the sentence starts at once; switched off,
    /// a sentence being played ends with a fade and the one in memory is
    /// dropped.
    pub fn set_whole_sentence(&mut self, on: bool, now: Timestamp, events: &mut Events) {
        if on == self.sentence.is_some() {
            return;
        }
        if on {
            let mut sentence = WholeSentence::new(self.sentence_config);
            if self.outbound.uplink().is_speaking() {
                sentence.speech_started(now);
            }
            self.sentence = Some(sentence);
            return;
        }
        if let Some(mut sentence) = self.sentence.take()
            && sentence.is_playing()
        {
            sentence.fade_block(&mut self.out);
            self.write_out();
            self.resync_speech(now, events);
        }
    }

    /// State of the "try my voice" mode (idle outside it).
    pub fn try_voice(&self) -> TryVoiceSnapshot {
        self.sentence
            .as_ref()
            .map_or_else(TryVoiceSnapshot::default, WholeSentence::snapshot)
    }

    /// The session supervisor, once languages are known.
    pub fn supervisor_mut(&mut self) -> Option<&mut Supervisor> {
        self.supervisor.as_mut()
    }

    /// Installs the supervisor, switched on if translation is. Speech
    /// already in progress is reported to it, so it connects at once, and
    /// its latency is measured from `now`. A block `carried` over from the
    /// replaced supervisor is restored first: it never connects past it.
    pub fn install_supervisor(
        &mut self,
        mut supervisor: Supervisor,
        carried: Option<BlockCause>,
        now: Timestamp,
        events: &mut Events,
    ) {
        if let Some(cause) = carried {
            supervisor.restore_block(cause);
        }
        self.relayed_speaking = self.outbound.uplink().is_speaking();
        if self.relayed_speaking {
            supervisor.speech_started();
            if self.active {
                self.latency.speech_started(now);
            }
        }
        if self.active {
            supervisor.enable();
        }
        self.supervisor = Some(supervisor);
        self.settle(events);
        // The previous supervisor's state (warm, blocked...) must not stay
        // published.
        if let Some(supervisor) = self.supervisor.as_ref() {
            self.state.sync_state(supervisor.state(), events);
        }
    }

    /// Switches translation on or off for this direction, at once. Switched
    /// on during speech, the latency of that speech is measured from `now`.
    pub fn set_active(&mut self, active: bool, now: Timestamp, events: &mut Events) {
        if active == self.active {
            return;
        }
        self.active = active;
        self.latency.cancel();
        if !active {
            self.outbound.purge_translation();
        } else if self.supervisor.is_some() && self.outbound.uplink().is_speaking() {
            self.latency.speech_started(now);
        }
        if let Some(supervisor) = self.supervisor.as_mut() {
            if active {
                supervisor.enable();
            } else {
                supervisor.disable();
            }
        }
        self.settle(events);
    }

    /// Applies at once what the supervisor did after a direct call to it
    /// (through [`OutboundDirection::supervisor_mut`]), so the snapshot is
    /// up to date without waiting for the next block.
    pub fn refresh(&mut self, events: &mut Events) {
        self.settle(events);
    }

    /// Whether translation is on for this direction.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Stops for good: drops the sessions (their adapters close them) and
    /// the streams.
    pub fn shutdown(&mut self, now: Timestamp, events: &mut Events) {
        self.set_active(false, now, events);
        self.supervisor = None;
        self.sentence = None;
        self.close_streams();
    }

    /// Drops the supervisor and its sessions (their adapters close them),
    /// so a session opened in one mode never serves another: late
    /// translation of a "try my voice" sentence must not reach the cable.
    /// Returns the cause of a block, for the next supervisor to keep.
    pub fn drop_supervisor(&mut self) -> Option<BlockCause> {
        self.outbound.purge_translation();
        self.latency.cancel();
        self.relayed_speaking = false;
        self.supervisor.take().and_then(|s| s.block_cause())
    }

    /// Published state of the direction.
    pub fn state(&self) -> &OutboundState {
        &self.state
    }

    /// Mutable published state (levels, usage, change flag).
    pub fn state_mut(&mut self) -> &mut OutboundState {
        &mut self.state
    }

    /// Polls the supervisor and applies what it produced.
    pub(super) fn settle(&mut self, events: &mut Events) {
        let Some(supervisor) = self.supervisor.as_mut() else {
            return;
        };
        supervisor.poll();
        self.state.apply_outputs_to(
            supervisor,
            &mut self.outbound,
            self.sentence.as_mut(),
            events,
        );
    }
}

impl std::fmt::Debug for OutboundDirection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OutboundDirection")
            .field("active", &self.active)
            .field("source", &self.source)
            .field("sink", &self.sink)
            .field("state", &self.state)
            .finish_non_exhaustive()
    }
}

/// Events waiting to be handed out.
pub type Events = VecDeque<EngineEvent>;

pub(super) fn uplink_route(route: SendRoute) -> UplinkRoute {
    match route {
        SendRoute::Discard => UplinkRoute::Discard,
        SendRoute::Hold => UplinkRoute::Hold,
        SendRoute::Send(_) => UplinkRoute::Send,
    }
}

/// `ago` before `now` (not before the clock's origin).
pub(super) fn before(now: Timestamp, ago: std::time::Duration) -> Timestamp {
    Timestamp::from_origin(now.since_origin().saturating_sub(ago))
}
