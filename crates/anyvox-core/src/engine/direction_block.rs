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
//!   translation is not pulled twice for the same 10 ms.

use crate::api::event::EngineEvent;
use crate::api::snapshot::OutputRoute;
use crate::audio::block::AudioBlock;
use crate::config::direction::Direction;
use crate::engine::direction::{Events, OutboundDirection, before, uplink_route};
use crate::pipeline::outbound::OutboundReport;
use crate::ports::clock::Timestamp;
use crate::session::action::SendRoute;
use crate::session::supervisor::Supervisor;
use crate::vad::SpeechChange;

impl OutboundDirection {
    /// Processes one microphone block captured from `start`, at `now`.
    pub(super) fn process_block(
        &mut self,
        now: Timestamp,
        start: Timestamp,
        block: &AudioBlock,
        events: &mut Events,
    ) {
        let report = self.outbound.detect(block);
        self.play_block(now, start, report, events);
    }

    /// Processes one block of silence standing in for a microphone gone or
    /// silent for too long, as if heard from `start`, at `now`.
    pub(super) fn process_missing(
        &mut self,
        now: Timestamp,
        start: Timestamp,
        events: &mut Events,
    ) {
        let report = self.outbound.detect_missing();
        self.play_block(now, start, report, events);
    }

    /// Processes a microphone block captured from `start` that silence
    /// already stood in for on the cable: detected and sent, not played.
    pub(super) fn process_caught_up(
        &mut self,
        start: Timestamp,
        block: &AudioBlock,
        events: &mut Events,
    ) {
        let mut report = self.outbound.detect(block);
        self.report_speech(start, &report);
        let route = self.send_route();
        let tx = self.supervisor.as_mut().and_then(Supervisor::sender);
        self.outbound
            .send_caught_up(&mut report, uplink_route(route), tx);
        self.after_send(route, &report, events);
    }

    /// Plays one block of silence standing in for a late microphone, at
    /// `now`: the cable, timers and latency go on and held audio keeps
    /// going out (or is dropped if the route says so); nothing is analysed.
    pub(super) fn process_gap(&mut self, now: Timestamp, events: &mut Events) {
        let mut report = OutboundReport::default();
        let route = self.send_route();
        let tx = self.supervisor.as_mut().and_then(Supervisor::sender);
        self.outbound.send(&mut report, uplink_route(route), tx);
        self.outbound.play_gap(&mut report, &mut self.out);
        self.after_send(route, &report, events);
        self.write_block(now, &report, events);
    }

    /// Sends, mixes and writes a detected block.
    fn play_block(
        &mut self,
        now: Timestamp,
        start: Timestamp,
        mut report: OutboundReport,
        events: &mut Events,
    ) {
        self.report_speech(start, &report);
        let route = self.send_route();
        let tx = self.supervisor.as_mut().and_then(Supervisor::sender);
        self.outbound
            .finish(&mut report, uplink_route(route), tx, &mut self.out);
        self.after_send(route, &report, events);
        self.write_block(now, &report, events);
    }

    /// Passes a speech change of the block captured from `start` to the
    /// supervisor and the latency measurement.
    fn report_speech(&mut self, start: Timestamp, report: &OutboundReport) {
        let Some(supervisor) = self.supervisor.as_mut() else {
            return;
        };
        match report.uplink.speech {
            Some(SpeechChange::Started) => {
                if self.active {
                    // Speech began before the block that confirmed it.
                    let onset_delay = self.outbound.uplink().onset_delay();
                    self.latency.speech_started(before(start, onset_delay));
                }
                supervisor.speech_started();
            }
            Some(SpeechChange::Ended) => {
                self.latency.speech_ended(start);
                supervisor.speech_ended();
            }
            None => {}
        }
    }

    /// Where the block's audio goes, read after its speech change, so the
    /// pre-roll queued on speech onset is held or sent, not discarded.
    fn send_route(&self) -> SendRoute {
        self.supervisor
            .as_ref()
            .map_or(SendRoute::Discard, Supervisor::route)
    }

    /// Reports held audio as sent once the uplink's queue is empty while
    /// sending, applies the supervisor's outputs and counts what was sent.
    fn after_send(&mut self, route: SendRoute, report: &OutboundReport, events: &mut Events) {
        if let Some(supervisor) = self.supervisor.as_mut()
            && matches!(route, SendRoute::Send(_))
            && self.outbound.uplink().queued_chunks() == 0
        {
            supervisor.held_audio_sent();
        }
        self.settle(events);
        self.state.add_sent_chunks(report.uplink.sent_chunks);
        self.state.record_sending(
            report.uplink.send_error.is_some(),
            self.outbound.uplink().dropped_chunks(),
        );
    }

    /// Measures latency and levels, then writes the block to the cable.
    fn write_block(&mut self, now: Timestamp, report: &OutboundReport, events: &mut Events) {
        let translated =
            report.translation_samples > 0 && self.outbound.output() == OutputRoute::Translation;
        if let Some(latency) = self.latency.block_written(now, translated) {
            self.state
                .set_latency(latency, self.latency.median().unwrap_or(latency));
            events.push_back(EngineEvent::LatencyMeasured {
                direction: Direction::Outbound,
                latency,
            });
        }
        self.state
            .record_levels(report.input.peak, report.output.peak);
        self.write_out();
    }
}
