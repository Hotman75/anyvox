//! Outbound direction as run by the engine: microphone stream, outbound
//! chain, session supervisor, latency and drift, virtual microphone stream.
//! The inbound direction runs on the same type ([`OutboundDirection::inbound`]):
//! the call application's audio instead of the microphone, the inbound
//! chain (no original, translation volume) and the headphones instead of
//! the cable.
//!
//! Echo: each direction records the envelope of what it plays
//! ([`EchoEnvelope`]); what it hears is compared with the other direction's
//! ([`SelfEchoGuard`]) and, outbound in speaker mode, the microphone is
//! closed while the inbound translation plays ([`MicGate`]). A block judged
//! to be echo is replaced with silence before speech detection.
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
//! Each block also feeds the direction's sound traces ([`EnvelopeTrace`]),
//! handed out by [`OutboundDirection::take_envelope`].
//!
//! Device streams are handled in `direction_streams.rs`, the block cadence
//! (microphone blocks, or silence standing in for them) in
//! `direction_cadence.rs`, each block in `direction_block.rs`.

use std::collections::VecDeque;
use std::time::Duration;

use crate::api::envelope::EnvelopeBatch;
use crate::api::event::EngineEvent;
use crate::api::try_voice::{TryVoiceOutcome, TryVoiceSnapshot};
use crate::audio::block::AudioBlock;
use crate::audio::drift::{DriftCompensator, DriftConfig, MAX_OUTPUT_SAMPLES};
use crate::config::direction::Direction;
use crate::config::volume::Volume;
use crate::echo::envelope::EchoEnvelope;
use crate::echo::mic_gate::{GateMode, MicGate};
use crate::echo::self_echo::SelfEchoGuard;
use crate::engine::outbound_state::{OutboundState, TranslationSink};
use crate::engine::source_target::SourceTarget;
use crate::engine::stream_slot::StreamSlot;
use crate::listen::compensation::Compensation;
use crate::metrics::envelope_trace::EnvelopeTrace;
use crate::metrics::latency::{DEFAULT_WINDOW, LatencyTracker};
use crate::pipeline::inbound::inbound_chain;
use crate::pipeline::outbound::{Outbound, OutboundConfig};
use crate::pipeline::recording::{Recording, RecordingConfig};
use crate::pipeline::send_gating::SendGating;
use crate::pipeline::uplink::UplinkRoute;
use crate::pipeline::whole_sentence::{SentenceEnd, WholeSentence, WholeSentenceConfig};
use crate::ports::clock::Timestamp;
use crate::ports::sink::AudioSink;
use crate::ports::source::AudioSource;
use crate::session::action::SendRoute;
use crate::session::policy::Policy;
use crate::session::state::BlockCause;
use crate::session::supervisor::Supervisor;
use crate::vad::energy::EnergyVad;

/// Level (linear RMS) from which a block played or heard counts for echo
/// (about -50 dBFS).
pub const ECHO_FLOOR: f32 = 0.003;

/// Audio kept at most by the inbound direction while it cannot be sent.
const INBOUND_HELD_MAX: Duration = Duration::from_secs(10);

/// Outbound chain settings tied to the session policy.
pub fn outbound_config(policy: &Policy) -> OutboundConfig {
    let mut config = OutboundConfig::default();
    config.uplink.speech_tail = policy.speech_tail;
    config.uplink.burst_factor = policy.burst_factor;
    config.downlink.audible_floor = policy.audible_floor;
    config
}

/// Chain configuration of the inbound direction: more is kept than for the
/// user's voice, so that a slow connection drops none of the first words.
fn inbound_config(policy: &Policy) -> OutboundConfig {
    let mut config = outbound_config(policy);
    config.uplink.held_max = INBOUND_HELD_MAX;
    config
}

/// The outbound direction (or the inbound one), block by block.
pub struct OutboundDirection {
    pub(super) direction: Direction,
    pub(super) outbound: Outbound,
    pub(super) supervisor: Option<Supervisor>,
    pub(super) source: StreamSlot<dyn AudioSource, SourceTarget>,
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
    /// Whether the user paused translation (see `direction_pause.rs`).
    pub(super) paused: bool,
    pub(super) state: OutboundState,
    pub(super) out: AudioBlock,
    pub(super) stretched: [f32; MAX_OUTPUT_SAMPLES],
    /// Whole-sentence sink, in the modes played by sentence only.
    pub(super) sentence: Option<WholeSentence>,
    /// Translated voice kept in memory instead of played (the "speak"
    /// mode to a file), while it records.
    pub(super) recording: Option<Recording>,
    sentence_config: WholeSentenceConfig,
    recording_max: std::time::Duration,
    /// Whether the translated voice is left out (read on screen instead).
    voice_silenced: bool,
    /// Whether the supervisor was last told that speech is going on.
    pub(super) relayed_speaking: bool,
    /// Envelope of what this direction played.
    pub(super) played: EchoEnvelope,
    /// Compares what this direction hears with what the other played.
    pub(super) echo_guard: SelfEchoGuard,
    /// Closes the microphone during inbound playback in speaker mode
    /// (never closes for the inbound direction).
    pub(super) mic_gate: MicGate,
    /// Blocks replaced with silence as echo so far.
    pub(super) echo_blocks: u64,
    /// Gain undoing the lowering of the listened application on what is
    /// heard ("listen" mode; unity otherwise).
    pub(super) compensation: Compensation,
    /// Sound traces: heard, sent and played, per 20 ms window.
    pub(super) envelope: EnvelopeTrace,
}

impl OutboundDirection {
    /// A direction without session (no languages yet) nor streams.
    pub fn new(policy: &Policy) -> Self {
        Self::build(
            Direction::Outbound,
            Outbound::new(Box::new(EnergyVad::default()), outbound_config(policy)),
            policy,
        )
    }

    /// The inbound direction (call application to headphones), playing the
    /// translation at `volume`; without session nor streams.
    pub fn inbound(policy: &Policy, volume: Volume) -> Self {
        Self::build(
            Direction::Inbound,
            inbound_chain(
                Box::new(EnergyVad::default()),
                inbound_config(policy),
                volume,
            ),
            policy,
        )
    }

    fn build(direction: Direction, outbound: Outbound, policy: &Policy) -> Self {
        Self {
            direction,
            outbound,
            supervisor: None,
            source: StreamSlot::new(),
            sink: StreamSlot::new(),
            latency: LatencyTracker::new(DEFAULT_WINDOW),
            drift: DriftCompensator::new(DriftConfig::default()),
            cursor: None,
            gap_since: None,
            stood_in_until: None,
            active: false,
            paused: false,
            state: OutboundState::for_direction(direction, policy.connection),
            out: AudioBlock::silence(),
            stretched: [0.0; MAX_OUTPUT_SAMPLES],
            sentence: None,
            recording: None,
            sentence_config: WholeSentenceConfig {
                audible_floor: policy.audible_floor,
                ..WholeSentenceConfig::default()
            },
            recording_max: policy.recording_max,
            relayed_speaking: false,
            played: EchoEnvelope::new(ECHO_FLOOR),
            echo_guard: SelfEchoGuard::new(ECHO_FLOOR),
            mic_gate: MicGate::default(),
            echo_blocks: 0,
            compensation: Compensation::new(),
            voice_silenced: false,
            envelope: EnvelopeTrace::new(),
        }
    }

    /// Which direction this is.
    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// Envelope of what this direction played, for the other one's echo
    /// guard.
    pub fn played(&self) -> &EchoEnvelope {
        &self.played
    }

    /// Speaker mode: closes the microphone while the inbound translation
    /// plays. Only the outbound direction hears the loudspeakers.
    pub fn set_speaker_mode(&mut self, on: bool) {
        self.mic_gate
            .set_speaker_mode(on && self.direction == Direction::Outbound);
    }

    /// Sets whose playback closes the microphone: the other direction's
    /// (speaker mode) or this one's own (the "speak" mode's echo guard).
    /// Only the outbound direction hears the loudspeakers.
    pub fn set_mic_closing(&mut self, mode: GateMode) {
        let mode = if self.direction == Direction::Outbound {
            mode
        } else {
            GateMode::Open
        };
        self.mic_gate.set_mode(mode);
    }

    /// Plays the original voice before the translation, or never (the
    /// "speak" mode). The inbound direction never plays the original.
    pub fn set_original_muted(&mut self, muted: bool) {
        if self.direction == Direction::Outbound {
            self.outbound.set_original_muted(muted);
        }
    }

    /// Sends speech only or continuously (the "listen" mode), from the next
    /// block: the uplink lets every block through and the supervisor keeps
    /// the stream open through pauses. What the supervisor does about it
    /// (a stream opened at once) is applied at once while active.
    pub fn set_gating(&mut self, gating: SendGating, events: &mut Events) {
        self.outbound.uplink_mut().set_gating(gating);
        if let Some(supervisor) = self.supervisor.as_mut() {
            supervisor.set_gating(gating);
        }
        if self.active {
            self.settle(events);
        }
    }

    /// Volume of what this direction plays (the translation, inbound).
    pub fn set_volume(&mut self, volume: Volume) {
        self.outbound.set_output_gain(volume.gain());
    }

    /// Leaves the translated voice out, or plays it again, at once: what
    /// was waiting to be played is dropped.
    pub fn set_voice_silenced(&mut self, silenced: bool) {
        if silenced && !self.voice_silenced {
            self.outbound.purge_translation();
        }
        self.voice_silenced = silenced;
    }

    /// The source is at `factor` of its own level from `from` (the
    /// listened application lowered): what is heard from then on is
    /// multiplied back by the inverse.
    pub fn compensate(&mut self, from: Timestamp, factor: f32) {
        self.compensation.record(from, factor);
    }

    /// The source is back at its own level: unity gain on what is heard.
    pub fn clear_compensation(&mut self) {
        self.compensation.clear();
    }

    /// Sound trace windows changed since the last call, if any.
    pub fn take_envelope(&mut self) -> Option<EnvelopeBatch> {
        self.envelope.take_batch()
    }

    /// Drops the sound trace windows changed since the last batch, without
    /// allocating one (nobody listens).
    pub fn clear_envelope(&mut self) {
        self.envelope.clear_changed();
    }

    /// Blocks heard that were replaced with silence as echo so far.
    pub fn echo_blocks(&self) -> u64 {
        self.echo_blocks
    }

    /// Plays whole sentences, ended as `end` says, or not, from `now`.
    /// Switched on during speech, the sentence starts at once; switched off,
    /// a sentence being played ends with a fade and the one in memory is
    /// dropped.
    pub fn set_whole_sentence(
        &mut self,
        end: Option<SentenceEnd>,
        now: Timestamp,
        events: &mut Events,
    ) {
        if end.is_some() == self.sentence.is_some() {
            return;
        }
        if let Some(end) = end {
            let mut sentence = WholeSentence::new(WholeSentenceConfig {
                end,
                ..self.sentence_config
            });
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

    /// Finishes the recording of "try my voice" ([`WholeSentence::finish`]):
    /// silence replaces the microphone from now on.
    pub fn finish_sentence(&mut self, now: Timestamp) {
        if let Some(sentence) = self.sentence.as_mut() {
            sentence.finish(now);
        }
    }

    /// How "try my voice" ended, once over ([`WholeSentence::outcome`]).
    pub fn sentence_outcome(&self) -> Option<TryVoiceOutcome> {
        self.sentence.as_ref().and_then(WholeSentence::outcome)
    }

    /// State of the "try my voice" mode (idle outside it).
    pub fn try_voice(&self) -> TryVoiceSnapshot {
        self.sentence
            .as_ref()
            .map_or_else(TryVoiceSnapshot::default, WholeSentence::snapshot)
    }

    /// Starts keeping the translation in memory instead of playing it,
    /// dropping any recording in progress.
    pub fn start_recording(&mut self) {
        let config = RecordingConfig {
            capacity: self.recording_max,
            audible_floor: self.sentence_config.audible_floor,
            ..RecordingConfig::default()
        };
        self.recording = Some(Recording::new(config));
    }

    /// Stops keeping the translation in memory: the recording so far.
    pub fn stop_recording(&mut self) -> Option<Recording> {
        self.recording.take()
    }

    /// The recording in progress.
    pub fn recording(&self) -> Option<&Recording> {
        self.recording.as_ref()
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
        supervisor.set_gating(self.outbound.uplink().gating());
        if self.paused {
            supervisor.pause();
        }
        self.relayed_speaking = self.outbound.uplink().is_speaking();
        if self.relayed_speaking {
            supervisor.speech_started();
            if self.active && !self.paused {
                self.latency.speech_started(now);
            }
        }
        if self.active {
            supervisor.enable();
        }
        self.supervisor = Some(supervisor);
        self.settle(events);
        // The previous supervisor's state (streaming, blocked...) must not stay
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
        self.state.reset_untranslated();
        if !active {
            self.outbound.purge_translation();
        } else if self.supervisor.is_some() && !self.paused && self.outbound.uplink().is_speaking()
        {
            self.latency.speech_started(now);
        }
        if let Some(supervisor) = self.supervisor.as_mut() {
            if active {
                // Switching on again is the user's retry: the language or
                // the model refused before may have been changed since, or
                // the key or its project put right on the service's side,
                // which nothing here can see. Other blocks have their own
                // way out (a key to add, a limit).
                if matches!(
                    supervisor.block_cause(),
                    Some(
                        BlockCause::Configuration
                            | BlockCause::KeyRejected
                            | BlockCause::VerificationRequired
                            | BlockCause::BillingStopped
                    )
                ) {
                    supervisor.unblock();
                }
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

    /// Whether speech is being heard.
    pub fn hears_speech(&self) -> bool {
        self.outbound.uplink().is_speaking()
    }

    /// Stops for good: drops the sessions (their adapters close them) and
    /// the streams.
    pub fn shutdown(&mut self, now: Timestamp, events: &mut Events) {
        self.set_active(false, now, events);
        self.supervisor = None;
        self.sentence = None;
        self.recording = None;
        self.close_streams();
    }

    /// Drops the supervisor and its sessions (their adapters close them),
    /// so a session opened in one mode never serves another: late
    /// translation of a "try my voice" sentence must not reach the cable.
    /// Returns the cause of a block, for the next supervisor to keep.
    pub fn drop_supervisor(&mut self) -> Option<BlockCause> {
        self.take_supervisor().and_then(|s| s.block_cause())
    }

    /// Like [`OutboundDirection::drop_supervisor`], but hands the
    /// supervisor back, for its replacement to take over its sessions while
    /// they close ([`Supervisor::take_over_closing`]).
    pub fn take_supervisor(&mut self) -> Option<Supervisor> {
        self.outbound.purge_translation();
        self.latency.cancel();
        self.state.reset_untranslated();
        self.relayed_speaking = false;
        self.supervisor.take()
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
        // Silence sent to a replaced session finishing is billed too.
        self.state
            .add_sent_chunks(supervisor.take_drain_chunks_sent());
        let sink = match (self.sentence.as_mut(), self.recording.as_mut()) {
            (Some(sentence), _) => TranslationSink::Sentence(sentence),
            (None, Some(recording)) => TranslationSink::Memory(recording),
            (None, None) if self.voice_silenced => TranslationSink::Silent,
            (None, None) => TranslationSink::Chain,
        };
        self.state
            .apply_outputs_into(supervisor, &mut self.outbound, sink, events);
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
