//! One 10 ms block of the outbound direction, in the forms the cadence
//! (`direction_cadence.rs`) asks for:
//!
//! - a microphone block, detected, sent and played;
//! - silence standing in for a microphone gone or silent for too long,
//!   through the whole chain (speech ends) without teaching the detector;
//! - silence standing in for a late microphone: played, and held audio
//!   keeps going out, but nothing is analysed;
//! - a late microphone block whose time silence already filled on the
//!   cable: detected and sent only, so the cable stays in real time and the
//!   translation is not pulled twice for the same 10 ms;
//! - a block someone else spoke, when each person has their own session:
//!   as the previous one, with silence the detector does not learn from.
//!
//! Each block also feeds the direction's sound traces ([`EnvelopeTrace`]):
//! what was heard once analysed, what went to the session once sent, what
//! was played once written, with the playback buffer's holes.

use crate::api::event::EngineEvent;
use crate::api::snapshot::OutputRoute;
use crate::audio::block::AudioBlock;
use crate::audio::format::BLOCK_DURATION;
use crate::audio::level::Level;
use crate::engine::direction::{Events, OutboundDirection, before, uplink_route};
use crate::metrics::envelope_trace::EnvelopeTrace;
use crate::pipeline::outbound::OutboundReport;
use crate::pipeline::whole_sentence::WholeSentence;
use crate::ports::clock::Timestamp;
use crate::session::action::SendRoute;
use crate::session::supervisor::Supervisor;
use crate::vad::SpeechChange;

impl OutboundDirection {
    /// Processes one microphone block captured from `start`, at `now`, its
    /// output played for the time from `slot` (`start` too, unless the
    /// block was held back to tell voices apart).
    pub(super) fn process_block(
        &mut self,
        now: Timestamp,
        start: Timestamp,
        slot: Timestamp,
        block: &AudioBlock,
        events: &mut Events,
    ) {
        self.hold_tail();
        let report = self.outbound.detect(block);
        self.trace_heard(start, &report);
        self.play_block(now, start, slot, report, events);
    }

    /// Processes one block of silence standing in for a microphone gone or
    /// silent for too long, as if heard from `start`, at `now`, its output
    /// played for the time from `slot`.
    pub(super) fn process_missing(
        &mut self,
        now: Timestamp,
        start: Timestamp,
        slot: Timestamp,
        events: &mut Events,
    ) {
        self.hold_tail();
        let report = self.outbound.detect_missing();
        self.trace_heard(start, &report);
        self.play_block(now, start, slot, report, events);
    }

    /// Processes a microphone block captured from `start` that silence
    /// already stood in for on the cable: detected and sent, not played.
    pub(super) fn process_caught_up(
        &mut self,
        start: Timestamp,
        block: &AudioBlock,
        events: &mut Events,
    ) {
        self.hold_tail();
        let report = self.outbound.detect(block);
        self.send_only(start, report, events);
    }

    /// As [`Self::process_caught_up`] for a block of `start` that is not for
    /// this session: it hears nothing.
    pub(super) fn process_unheard(&mut self, start: Timestamp, events: &mut Events) {
        self.hold_tail();
        let report = self.outbound.detect_missing();
        self.send_only(start, report, events);
    }

    /// Sends a detected block without playing anything.
    fn send_only(&mut self, start: Timestamp, mut report: OutboundReport, events: &mut Events) {
        self.trace_heard(start, &report);
        self.report_speech(start, &report);
        let route = self.send_route();
        let tx = self.supervisor.as_mut().and_then(Supervisor::sender);
        self.outbound
            .send_caught_up(&mut report, uplink_route(route), tx);
        self.count_speech(route);
        self.after_send(route, &report, events);
    }

    /// Plays one block of silence standing in for a late microphone, for
    /// the time from `start`, at `now`: the cable, timers and latency go on
    /// and held audio keeps going out (or is dropped if the route says so);
    /// nothing is analysed.
    pub(super) fn process_gap(&mut self, now: Timestamp, start: Timestamp, events: &mut Events) {
        let mut report = OutboundReport::default();
        let route = self.send_route();
        let tx = self.supervisor.as_mut().and_then(Supervisor::sender);
        self.outbound.send(&mut report, uplink_route(route), tx);
        if self.sentence.is_none() {
            self.outbound.play_gap(&mut report, &mut self.out);
        }
        self.after_send(route, &report, events);
        self.write_block(now, start, &report, events);
    }

    /// Sends, mixes and writes a detected block. In the "try my voice" mode
    /// nothing is mixed: the sentence sink gives the block.
    fn play_block(
        &mut self,
        now: Timestamp,
        start: Timestamp,
        slot: Timestamp,
        mut report: OutboundReport,
        events: &mut Events,
    ) {
        self.report_speech(start, &report);
        let route = self.send_route();
        let tx = self.supervisor.as_mut().and_then(Supervisor::sender);
        if self.sentence.is_some() {
            self.outbound.send(&mut report, uplink_route(route), tx);
        } else {
            self.outbound
                .finish(&mut report, uplink_route(route), tx, &mut self.out);
        }
        self.count_speech(route);
        self.after_send(route, &report, events);
        self.write_block(now, slot, &report, events);
    }

    /// Traces the block just analysed, captured from `start`, as heard.
    fn trace_heard(&mut self, start: Timestamp, report: &OutboundReport) {
        let ordinal = self.outbound.uplink().analysed_blocks().saturating_sub(1);
        let peak = self.heard_peak(report);
        self.envelope.captured(start, ordinal, peak);
    }

    /// Peak of the block just heard, the other voices' included.
    fn heard_peak(&self, report: &OutboundReport) -> f32 {
        report.input.peak.max(self.others_peak)
    }

    /// Passes a speech change of the block captured from `start` to the
    /// sentence sink, the supervisor and the latency measurement. While a
    /// sentence plays, the supervisor is not told (see
    /// [`OutboundDirection::resync_speech`]).
    fn report_speech(&mut self, start: Timestamp, report: &OutboundReport) {
        if let Some(sentence) = self.sentence.as_mut() {
            match report.uplink.speech {
                Some(SpeechChange::Started) => sentence.speech_started(start),
                Some(SpeechChange::Ended) => sentence.speech_ended(start),
                None => {}
            }
        }
        if self.is_playing_sentence() {
            return;
        }
        match report.uplink.speech {
            Some(SpeechChange::Started) => {
                // Speech began before the block that confirmed it.
                let onset = before(start, self.outbound.uplink().onset_delay());
                self.relay_speech(true, onset);
            }
            Some(SpeechChange::Ended) => self.relay_speech(false, start),
            None => {}
        }
    }

    /// Tells the supervisor and the latency measurement that speech began
    /// or ended at `at`.
    fn relay_speech(&mut self, speaking: bool, at: Timestamp) {
        let Some(supervisor) = self.supervisor.as_mut() else {
            return;
        };
        self.relayed_speaking = speaking;
        if speaking {
            if self.active {
                self.latency.speech_started(at);
            }
            supervisor.speech_started();
        } else {
            self.latency.speech_ended(at);
            supervisor.speech_ended();
        }
    }

    /// Once a sentence is over, brings the supervisor and the sentence sink
    /// up to date with speech that began or ended during its playback.
    pub(super) fn resync_speech(&mut self, now: Timestamp, events: &mut Events) {
        let speaking = self.outbound.uplink().is_speaking();
        if speaking && let Some(sentence) = self.sentence.as_mut() {
            sentence.speech_started(now);
        }
        if speaking != self.relayed_speaking {
            self.relay_speech(speaking, now);
            self.settle(events);
        }
    }

    /// Whether a whole sentence is being played.
    fn is_playing_sentence(&self) -> bool {
        self.sentence
            .as_ref()
            .is_some_and(WholeSentence::is_playing)
    }

    /// Keeps the uplink's send tail open while audio goes to a session: the
    /// state machine, not the uplink, decides when the stream ends (once
    /// the translation is quiet, see `session/tail.rs`), and the session
    /// goes on receiving the captured silence at real time meanwhile. With
    /// continuous sending the uplink also lets audio through while it is
    /// held for a session opening.
    fn hold_tail(&mut self) {
        let open = matches!(self.send_route(), SendRoute::Send(_));
        self.outbound.uplink_mut().keep_tail_open(open);
    }

    /// Counts an analysed block of speech that went to the session, to tell
    /// when nothing is translated, or the silence that makes it old news.
    fn count_speech(&mut self, route: SendRoute) {
        if !self.hears_speech() {
            self.state.silence_heard(BLOCK_DURATION);
        } else if matches!(route, SendRoute::Send(_)) {
            self.state.speech_sent(BLOCK_DURATION);
        }
    }

    /// Where the block's audio goes, read after its speech change, so the
    /// pre-roll queued on speech onset is held or sent, not discarded.
    /// Nothing goes out while a sentence plays.
    fn send_route(&self) -> SendRoute {
        if self.is_playing_sentence() {
            return SendRoute::Discard;
        }
        self.supervisor
            .as_ref()
            .map_or(SendRoute::Discard, Supervisor::route)
    }

    /// Reports held audio as sent once the uplink's queue is empty while
    /// sending, applies the supervisor's outputs and counts what was sent.
    /// Reported only while the flush is awaited: each report runs the state
    /// machine, which would judge the tail before `settle` has read the
    /// translated audio already received.
    fn after_send(&mut self, route: SendRoute, report: &OutboundReport, events: &mut Events) {
        if let Some(supervisor) = self.supervisor.as_mut()
            && matches!(route, SendRoute::Send(_))
            && supervisor.awaits_held_audio()
            && self.outbound.uplink().queued_chunks() == 0
        {
            supervisor.held_audio_sent();
        }
        let envelope: &mut EnvelopeTrace = &mut self.envelope;
        self.outbound
            .uplink_mut()
            .take_sent(|ordinal, peak| envelope.sent(ordinal, peak));
        self.settle(events);
        self.state.add_sent_chunks(report.uplink.sent_chunks);
        self.state.record_sending(
            report.uplink.send_error.is_some(),
            self.outbound.uplink().dropped_chunks(),
        );
    }

    /// Measures latency and levels, then writes the block for the time from
    /// `slot` to the output. In the "try my voice" mode the block is the
    /// sentence sink's, never the original voice.
    fn write_block(
        &mut self,
        now: Timestamp,
        slot: Timestamp,
        report: &OutboundReport,
        events: &mut Events,
    ) {
        let mut output_peak = report.output.peak;
        let mut played = report.played;
        let mut sentence_over = false;
        let mut sentence_started = false;
        if let Some(sentence) = self.sentence.as_mut() {
            let was_playing = sentence.is_playing();
            sentence.next_block(now, &mut self.out);
            sentence_over = was_playing && !sentence.is_playing();
            sentence_started = !was_playing && sentence.is_playing();
            output_peak = Level::measure(self.out.samples()).peak;
            played = output_peak;
        }
        let mut out = std::mem::take(&mut self.out);
        for extra in self.extras_mut() {
            let peak = extra.play_over(&mut out);
            output_peak = output_peak.max(peak);
            played = played.max(peak);
        }
        self.out = out;
        self.envelope.played(slot, played);
        self.envelope
            .playback(self.outbound.downlink().playback().stats());
        let translated =
            report.translation_samples > 0 && self.outbound.output() == OutputRoute::Translation;
        if let Some(latency) = self.latency.block_written(now, translated) {
            self.report_latency(now, latency, events);
        }
        self.state
            .record_levels(self.heard_peak(report), output_peak);
        self.write_out();
        if sentence_started && self.relayed_speaking {
            // Cut while the user still speaks: nothing is sent during the
            // playback, so the stream's tail runs now rather than after it
            // (silence sent and billed for nothing).
            self.relay_speech(false, now);
            self.settle(events);
        }
        if sentence_over {
            self.resync_speech(now, events);
        }
    }

    /// Publishes a latency just measured, already in the tracker.
    pub(super) fn report_latency(
        &mut self,
        now: Timestamp,
        latency: std::time::Duration,
        events: &mut Events,
    ) {
        self.state
            .set_latency(latency, self.latency.median().unwrap_or(latency));
        self.state.connection_mut().on_latency(latency, now);
        events.push_back(EngineEvent::LatencyMeasured {
            direction: self.direction,
            latency,
        });
    }
}
