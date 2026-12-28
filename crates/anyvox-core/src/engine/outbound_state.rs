//! What a direction publishes: its snapshot, session usage and meter
//! peaks, and the supervisor outputs that change them. Named after the
//! outbound direction, which came first; the inbound one uses it too
//! ([`OutboundState::for_direction`]).

use std::time::Duration;

use crate::api::connection::ConnectionQuality;
use crate::api::event::EngineEvent;
use crate::api::levels::DirectionLevels;
use crate::api::snapshot::DirectionSnapshot;
use crate::audio::format::UPLINK_CHUNK_DURATION;
use crate::audio::playback_stats::PlaybackStats;
use crate::config::direction::Direction;
use crate::engine::direction::Events;
use crate::engine::untranslated_watch::UntranslatedWatch;
use crate::error::ErrorCode;
use crate::metrics::connection::ConnectionMonitor;
use crate::metrics::connection_thresholds::ConnectionThresholds;
use crate::metrics::usage::UsageTotals;
use crate::pipeline::outbound::Outbound;
use crate::pipeline::recording::Recording;
use crate::pipeline::whole_sentence::WholeSentence;
use crate::ports::clock::Timestamp;
use crate::session::state::SessionState;
use crate::session::supervisor::{Supervisor, SupervisorOutput};
use crate::text::fragment::TextKind;

/// Step the published playback backlog is rounded down to, so the snapshot
/// does not change on every block.
const BACKLOG_STEP: Duration = Duration::from_millis(10);

/// Where a direction's translated audio goes.
#[derive(Debug)]
pub enum TranslationSink<'a> {
    /// The chain, mixed and played as it comes.
    Chain,
    /// Nowhere: the user reads the translation instead of hearing it.
    Silent,
    /// The whole-sentence sink, played once each sentence is over.
    Sentence(&'a mut WholeSentence),
    /// Memory, for a file ("speak" to a file): never played.
    Memory(&'a mut Recording),
}

/// Published state of one direction (the outbound one by default).
#[derive(Clone, Debug)]
pub struct OutboundState {
    direction: Direction,
    connection: ConnectionMonitor,
    snapshot: DirectionSnapshot,
    /// The stream that fails now, shown again once an error of the session
    /// that took its place is over.
    stream_error: Option<ErrorCode>,
    usage: UsageTotals,
    peaks: DirectionLevels,
    longest_backlog: Duration,
    untranslated: UntranslatedWatch,
    /// Translated words came since they were last taken.
    words_received: bool,
    /// A translated voice came and was left out since last taken.
    voice_left_out: bool,
    changed: bool,
    /// Only the sending counters changed: published at a slower pace.
    counters_changed: bool,
    usage_changed: bool,
}

impl Default for OutboundState {
    fn default() -> Self {
        Self::for_direction(Direction::Outbound, ConnectionThresholds::default())
    }
}

impl OutboundState {
    /// Nothing measured yet, for the outbound direction.
    pub fn new() -> Self {
        Self::default()
    }

    /// Nothing measured yet, for `direction`, judging its connection with
    /// `thresholds`.
    pub fn for_direction(direction: Direction, thresholds: ConnectionThresholds) -> Self {
        Self {
            direction,
            connection: ConnectionMonitor::new(thresholds),
            snapshot: DirectionSnapshot::default(),
            stream_error: None,
            usage: UsageTotals::default(),
            peaks: DirectionLevels::default(),
            longest_backlog: Duration::ZERO,
            untranslated: UntranslatedWatch::default(),
            words_received: false,
            voice_left_out: false,
            changed: false,
            counters_changed: false,
            usage_changed: false,
        }
    }

    /// Direction whose state this is.
    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// The connection quality monitor, fed by the direction.
    pub fn connection_mut(&mut self) -> &mut ConnectionMonitor {
        &mut self.connection
    }

    /// Judges the connection quality at `now` and publishes it if it
    /// changed.
    pub fn update_connection(&mut self, now: Timestamp, events: &mut Events) {
        if let Some(quality) = self.connection.update(now) {
            self.set_connection(quality, events);
        }
    }

    fn set_connection(&mut self, quality: ConnectionQuality, events: &mut Events) {
        self.snapshot.connection = quality;
        self.changed = true;
        events.push_back(EngineEvent::ConnectionChanged {
            direction: self.direction,
            quality,
        });
    }

    /// The direction's snapshot.
    pub fn snapshot(&self) -> &DirectionSnapshot {
        &self.snapshot
    }

    /// Usage of this run of the engine (tokens and audio sent).
    pub fn usage(&self) -> UsageTotals {
        self.usage
    }

    /// Whether the snapshot changed since the last call.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Whether only the sending counters (refusals, dropped chunks) changed
    /// since the last call; they may change on every block while the
    /// session's queue is full, so the engine publishes them at a slower
    /// pace than [`OutboundState::take_changed`].
    pub fn take_counters_changed(&mut self) -> bool {
        std::mem::take(&mut self.counters_changed)
    }

    /// Whether usage changed since the last call.
    pub fn take_usage_changed(&mut self) -> bool {
        std::mem::take(&mut self.usage_changed)
    }

    /// Whether translated words came since the last call.
    pub fn take_words_received(&mut self) -> bool {
        std::mem::take(&mut self.words_received)
    }

    /// Whether a translated voice came and was not played, the user reading
    /// it instead, since the last call.
    pub fn take_voice_left_out(&mut self) -> bool {
        std::mem::take(&mut self.voice_left_out)
    }

    /// Highest peaks since the last call.
    pub fn take_peaks(&mut self) -> DirectionLevels {
        std::mem::take(&mut self.peaks)
    }

    /// Applies every pending supervisor output to the chain and the snapshot.
    pub fn apply_outputs(
        &mut self,
        supervisor: &mut Supervisor,
        outbound: &mut Outbound,
        events: &mut Events,
    ) {
        self.apply_outputs_to(supervisor, outbound, None, events);
    }

    /// Like [`OutboundState::apply_outputs`], translated audio going to
    /// `sentence` instead of the chain when there is one ("try my voice").
    pub fn apply_outputs_to(
        &mut self,
        supervisor: &mut Supervisor,
        outbound: &mut Outbound,
        sentence: Option<&mut WholeSentence>,
        events: &mut Events,
    ) {
        let sink = match sentence {
            Some(sentence) => TranslationSink::Sentence(sentence),
            None => TranslationSink::Chain,
        };
        self.apply_outputs_into(supervisor, outbound, sink, events);
    }

    /// Like [`OutboundState::apply_outputs`], translated audio going to
    /// `sink`.
    pub fn apply_outputs_into(
        &mut self,
        supervisor: &mut Supervisor,
        outbound: &mut Outbound,
        mut sink: TranslationSink<'_>,
        events: &mut Events,
    ) {
        while let Some(output) = supervisor.next_output() {
            match output {
                SupervisorOutput::Translated(pcm) => {
                    // Judged as received, whether it is played, kept for
                    // the end of a sentence or recorded.
                    let voice = self.untranslated.received(&pcm);
                    match &mut sink {
                        TranslationSink::Chain => {
                            outbound.push_translation(&pcm);
                        }
                        TranslationSink::Silent => self.voice_left_out |= voice,
                        TranslationSink::Sentence(sentence) => sentence.push(&pcm),
                        TranslationSink::Memory(recording) => recording.push(&pcm),
                    }
                }
                // A voice being tried is no part of the conversation.
                SupervisorOutput::Text(fragment) => {
                    self.words_received |= fragment.kind == TextKind::Translated;
                    let trial = matches!(&sink, TranslationSink::Sentence(s) if s.is_on_request());
                    if !trial {
                        events.push_back(EngineEvent::Text {
                            direction: self.direction,
                            fragment,
                        });
                    }
                }
                SupervisorOutput::OutputChanged(route) => {
                    outbound.set_output(route);
                    self.snapshot.output = route;
                    self.changed = true;
                    events.push_back(EngineEvent::OutputRouteChanged {
                        direction: self.direction,
                        output: route,
                    });
                }
                SupervisorOutput::StateChanged(state) => {
                    self.snapshot.state = state;
                    if state == SessionState::Streaming {
                        // A missing device is still missing: its stream tells
                        // when that is over.
                        self.clear_error_if(|code| !code.is_stream_error());
                    }
                    self.changed = true;
                    self.connection.on_state(state);
                    events.push_back(EngineEvent::StateChanged {
                        direction: self.direction,
                        state,
                    });
                }
                SupervisorOutput::Error(code) => {
                    self.set_error(code);
                    self.connection.on_error(code);
                    events.push_back(EngineEvent::Error {
                        direction: Some(self.direction),
                        code,
                    });
                }
                SupervisorOutput::PlayedSessionChanged => {
                    if matches!(sink, TranslationSink::Chain) {
                        outbound.end_translation_response();
                    }
                }
                SupervisorOutput::Usage(delta) => {
                    self.usage.tokens = self.usage.tokens.saturating_add(delta);
                    self.usage_changed = true;
                }
                SupervisorOutput::Closed(reason) => self.connection.on_closed(reason),
            }
        }
        self.record_dropped_translation(supervisor.dropped_translation());
    }

    /// Publishes `state` if the snapshot shows another one: a supervisor
    /// that replaces another starts without reporting its state.
    pub fn sync_state(&mut self, state: SessionState, events: &mut Events) {
        if self.snapshot.state == state {
            return;
        }
        self.snapshot.state = state;
        self.changed = true;
        self.connection.on_state(state);
        events.push_back(EngineEvent::StateChanged {
            direction: self.direction,
            state,
        });
    }

    /// Records the total of translated audio dropped so far: a counter,
    /// which may change on every block, published like the sending ones.
    pub fn record_dropped_translation(&mut self, dropped_total: u64) {
        if dropped_total != self.snapshot.dropped_translation {
            self.snapshot.dropped_translation = dropped_total;
            self.counters_changed = true;
        }
    }

    /// Records the last error.
    pub fn set_error(&mut self, code: ErrorCode) {
        if code.is_stream_error() {
            self.stream_error = Some(code);
        }
        self.snapshot.last_error = Some(code);
        self.changed = true;
    }

    /// Records whether the application listened to is missing.
    pub fn set_app_missing(&mut self, missing: bool) {
        if missing != self.snapshot.app_missing {
            self.snapshot.app_missing = missing;
            self.changed = true;
        }
    }

    /// Counts `duration` of speech sent to the service, until some
    /// translated sound comes back.
    pub fn speech_sent(&mut self, duration: Duration) {
        self.untranslated.speech_sent(duration);
    }

    /// Counts `duration` without speech: after long enough, speech left
    /// untranslated is forgotten.
    pub fn silence_heard(&mut self, duration: Duration) {
        self.untranslated.silence_heard(duration);
    }

    /// Forgets the speech left untranslated (stopped, or other languages).
    pub fn reset_untranslated(&mut self) {
        self.untranslated.reset();
    }

    /// Publishes whether speech goes untranslated, if that changed.
    pub fn update_untranslated(&mut self, events: &mut Events) {
        let untranslated = self.untranslated.is_untranslated();
        if untranslated != self.snapshot.untranslated {
            self.snapshot.untranslated = untranslated;
            self.changed = true;
            events.push_back(EngineEvent::UntranslatedChanged {
                direction: self.direction,
                untranslated,
            });
        }
    }

    /// Clears the last error if `which` selects it.
    pub fn clear_error_if(&mut self, which: impl Fn(ErrorCode) -> bool) {
        if self.snapshot.last_error.is_some_and(which) {
            self.snapshot.last_error = self.stream_error;
            self.changed = true;
        }
    }

    /// Clears the error of the streams: they work again, or are closed.
    pub fn clear_stream_error(&mut self) {
        self.stream_error = None;
        self.clear_error_if(ErrorCode::is_stream_error);
    }

    /// Records a latency measurement and the new median.
    pub fn set_latency(&mut self, last: Duration, median: Duration) {
        self.snapshot.last_latency = Some(last);
        self.snapshot.median_latency = Some(median);
        self.changed = true;
    }

    /// Records the playback backlog, rounded down to 10 ms.
    pub fn set_backlog(&mut self, backlog: Duration) {
        self.longest_backlog = self.longest_backlog.max(backlog);
        let steps = backlog.as_nanos() / BACKLOG_STEP.as_nanos();
        let rounded = BACKLOG_STEP * u32::try_from(steps).unwrap_or(u32::MAX);
        if rounded != self.snapshot.playback_backlog {
            self.snapshot.playback_backlog = rounded;
            self.changed = true;
        }
    }

    /// Longest playback backlog since [`Self::restart_longest_backlog`].
    pub fn longest_backlog(&self) -> Duration {
        self.longest_backlog
    }

    /// Translation is being switched on: the longest backlog starts over.
    pub fn restart_longest_backlog(&mut self) {
        self.longest_backlog = Duration::ZERO;
    }

    /// How long the output ran dry because this computer was late, since
    /// translation was switched on.
    pub fn stalled(&self) -> Duration {
        self.connection.stalled()
    }

    /// Records the playback counters (holes and ends of stream).
    pub fn set_playback_stats(&mut self, stats: PlaybackStats) {
        if stats != self.snapshot.playback {
            self.snapshot.playback = stats;
            self.changed = true;
        }
    }

    /// Counts uplink chunks sent to the service.
    pub fn add_sent_chunks(&mut self, chunks: usize) {
        if chunks == 0 {
            return;
        }
        let chunks = u32::try_from(chunks).unwrap_or(u32::MAX);
        let sent = UPLINK_CHUNK_DURATION
            .checked_mul(chunks)
            .unwrap_or(Duration::MAX);
        self.usage.sent_audio = self.usage.sent_audio.saturating_add(sent);
        self.usage_changed = true;
    }

    /// Records how sending went in one block: whether the session refused
    /// audio, and the total of chunks the uplink dropped so far.
    pub fn record_sending(&mut self, refused: bool, dropped_total: u64) {
        if refused {
            self.snapshot.send_errors = self.snapshot.send_errors.saturating_add(1);
            self.counters_changed = true;
        }
        if dropped_total != self.snapshot.dropped_outgoing {
            self.snapshot.dropped_outgoing = dropped_total;
            self.counters_changed = true;
        }
    }

    /// Raises the meter peaks.
    pub fn record_levels(&mut self, input_peak: f32, output_peak: f32) {
        self.peaks.input_peak = self.peaks.input_peak.max(input_peak);
        self.peaks.output_peak = self.peaks.output_peak.max(output_peak);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backlog_is_rounded_and_flags_changes() {
        let mut state = OutboundState::new();
        state.set_backlog(Duration::from_millis(37));
        assert_eq!(state.snapshot().playback_backlog, Duration::from_millis(30));
        assert!(state.take_changed());
        state.set_backlog(Duration::from_millis(39));
        assert!(!state.take_changed(), "same step");
    }

    #[test]
    fn stream_error_outlives_those_of_the_session() {
        let mut state = OutboundState::new();
        state.set_error(ErrorCode::VirtualMicMissing);
        state.set_error(ErrorCode::Network);
        state.clear_error_if(|code| !code.is_stream_error());
        assert_eq!(
            state.snapshot().last_error,
            Some(ErrorCode::VirtualMicMissing)
        );
        state.clear_stream_error();
        assert_eq!(state.snapshot().last_error, None);
    }

    #[test]
    fn playback_stats_are_published_once_changed() {
        let mut state = OutboundState::new();
        let mut stats = PlaybackStats::default();
        state.set_playback_stats(stats);
        assert!(!state.take_changed());
        stats.record_gap(40);
        state.set_playback_stats(stats);
        assert!(state.take_changed());
        assert_eq!(state.snapshot().playback.gap_ms, 40);
    }

    #[test]
    fn counts_sent_audio_and_keeps_highest_peaks() {
        let mut state = OutboundState::new();
        state.add_sent_chunks(3);
        assert_eq!(state.usage().sent_audio, Duration::from_millis(300));
        assert!(state.take_usage_changed());
        state.record_levels(0.2, 0.1);
        state.record_levels(0.1, 0.4);
        let peaks = state.take_peaks();
        assert_eq!((peaks.input_peak, peaks.output_peak), (0.2, 0.4));
        assert_eq!(state.take_peaks(), DirectionLevels::default());
    }

    #[test]
    fn counts_refusals_and_follows_dropped_chunks() {
        let mut state = OutboundState::new();
        state.record_sending(false, 0);
        assert!(!state.take_counters_changed());
        state.record_sending(true, 0);
        state.record_sending(true, 4);
        assert!(state.take_counters_changed());
        assert!(!state.take_changed(), "counters only, published slower");
        assert_eq!(state.snapshot().send_errors, 2);
        assert_eq!(state.snapshot().dropped_outgoing, 4);
        state.record_sending(false, 4);
        assert!(!state.take_counters_changed());
    }

    #[test]
    fn inbound_state_reports_for_the_inbound_direction() {
        let mut state =
            OutboundState::for_direction(Direction::Inbound, ConnectionThresholds::default());
        let mut events = Events::new();
        state.sync_state(
            SessionState::Blocked(crate::session::state::BlockCause::Quota),
            &mut events,
        );
        state.update_connection(Timestamp::from_origin(Duration::ZERO), &mut events);
        assert!(events.iter().all(|e| matches!(
            e,
            EngineEvent::StateChanged {
                direction: Direction::Inbound,
                ..
            } | EngineEvent::ConnectionChanged {
                direction: Direction::Inbound,
                ..
            }
        )));
        assert_eq!(
            state.snapshot().connection,
            ConnectionQuality::Unavailable(crate::api::connection::UnavailableCause::Quota)
        );
    }

    #[test]
    fn dropped_translation_is_a_counter() {
        let mut state = OutboundState::new();
        state.record_dropped_translation(0);
        assert!(!state.take_counters_changed());
        state.record_dropped_translation(3);
        assert!(state.take_counters_changed());
        assert!(!state.take_changed(), "counters only, published slower");
        assert_eq!(state.snapshot().dropped_translation, 3);
        state.record_dropped_translation(3);
        assert!(!state.take_counters_changed());
    }
}
