//! From what both directions of a `two-way` run heard to its measurements.
//!
//! Every time is in seconds from the replay of the microphone file's first
//! sample. The other party's sentences are those of the call file (replayed
//! from the same instant) or of what the engine captured from the real
//! application, placed on the wall clock. Only times and counts come out.

use std::time::{Duration, Instant};

use anyvox_core::api::snapshot::DirectionSnapshot;

use crate::analysis::{file_spans, timed_spans};
use crate::cross_talk::{DirectionPairing, pair_direction};
use crate::sentences::{Pairing, Span};
use crate::timeline::{Timeline, samples_to_seconds};
use crate::two_way_metrics::DirectionMetrics;

/// One recorded output or capture, with the clock of its samples.
#[derive(Clone, Debug, Default)]
pub struct Recorded {
    /// The samples (kept in memory only).
    pub samples: Vec<f32>,
    /// When each sample was played or captured, once it started.
    pub timeline: Option<Timeline>,
    /// Samples the recording sink played as silence, if it is a sink.
    pub underrun: Option<u64>,
    /// Samples the capture lost, if it is a capture.
    pub glitched: Option<u64>,
}

impl Recorded {
    /// Its sound segments from `origin` (none before it started).
    pub fn spans(&self, origin: Instant) -> Vec<Span> {
        self.timeline
            .as_ref()
            .map(|timeline| timed_spans(&self.samples, timeline, origin))
            .unwrap_or_default()
    }

    fn seconds(&self) -> f64 {
        samples_to_seconds(self.samples.len())
    }
}

/// The other party's voice.
#[derive(Debug)]
pub enum CallAudio<'a> {
    /// The call file, replayed with the microphone file.
    File(&'a [f32]),
    /// What the engine captured from the real application.
    App(&'a Recorded),
}

impl CallAudio<'_> {
    fn spans(&self, origin: Instant) -> Vec<Span> {
        match self {
            Self::File(samples) => file_spans(samples),
            Self::App(recorded) => recorded.spans(origin),
        }
    }

    fn seconds(&self) -> f64 {
        match self {
            Self::File(samples) => samples_to_seconds(samples.len()),
            Self::App(recorded) => recorded.seconds(),
        }
    }

    fn glitched(&self) -> Option<u64> {
        match self {
            Self::File(_) => None,
            Self::App(recorded) => recorded.glitched,
        }
    }
}

/// What a run collected.
#[derive(Debug)]
pub struct Collected<'a> {
    /// The microphone file.
    pub mic: &'a [f32],
    /// The other party.
    pub call: CallAudio<'a>,
    /// What went to the call.
    pub sent: &'a Recorded,
    /// What the user heard.
    pub heard: &'a Recorded,
    /// Replay instant of the files' first sample, once they started.
    pub origin: Option<Instant>,
}

/// Both directions measured, and the call's sound segments.
#[derive(Debug)]
pub struct Measured {
    /// Microphone to the call.
    pub outbound: DirectionPairing,
    /// Call to the user.
    pub inbound: DirectionPairing,
    /// The other party's sound segments (for the echo count).
    pub call_spans: Vec<Span>,
}

impl Collected<'_> {
    /// Pairs each direction's sentences with its output.
    pub fn measure(&self) -> Measured {
        let Some(origin) = self.origin else {
            let empty = || DirectionPairing {
                own: Pairing {
                    sentences: Vec::new(),
                    stray: 0,
                },
                crossed: 0,
            };
            return Measured {
                outbound: empty(),
                inbound: empty(),
                call_spans: Vec::new(),
            };
        };
        let mic_spans = file_spans(self.mic);
        let call_spans = self.call.spans(origin);
        Measured {
            outbound: pair_direction(&mic_spans, &call_spans, &self.sent.spans(origin)),
            inbound: pair_direction(&call_spans, &mic_spans, &self.heard.spans(origin)),
            call_spans,
        }
    }

    /// The outbound block of the metrics.
    pub fn outbound(
        &self,
        pairing: DirectionPairing,
        latencies: Vec<Duration>,
        snapshot: &DirectionSnapshot,
    ) -> DirectionMetrics {
        direction(
            samples_to_seconds(self.mic.len()),
            self.sent,
            self.sent.glitched,
            pairing,
            latencies,
            snapshot,
        )
    }

    /// The inbound block of the metrics.
    pub fn inbound(
        &self,
        pairing: DirectionPairing,
        latencies: Vec<Duration>,
        snapshot: &DirectionSnapshot,
    ) -> DirectionMetrics {
        direction(
            self.call.seconds(),
            self.heard,
            self.call.glitched(),
            pairing,
            latencies,
            snapshot,
        )
    }
}

fn direction(
    input_seconds: f64,
    output: &Recorded,
    glitched: Option<u64>,
    pairing: DirectionPairing,
    engine_latencies: Vec<Duration>,
    snapshot: &DirectionSnapshot,
) -> DirectionMetrics {
    DirectionMetrics {
        input_seconds,
        output_seconds: output.seconds(),
        engine_latencies,
        dropped_translation: snapshot.dropped_translation,
        dropped_outgoing: snapshot.dropped_outgoing,
        send_errors: snapshot.send_errors,
        underrun_samples: output.underrun,
        capture_glitched_samples: glitched,
        pairing,
    }
}

#[cfg(test)]
mod tests {
    use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
    use anyvox_testkit::signals;

    use super::*;

    const RATE: u32 = INTERNAL_SAMPLE_RATE;

    fn silence(ms: u64) -> Vec<f32> {
        signals::silence(RATE, Duration::from_millis(ms))
    }

    fn speech(ms: u64) -> Vec<f32> {
        signals::sine(RATE, 300.0, 0.5, Duration::from_millis(ms))
    }

    #[test]
    fn measures_both_directions_apart() {
        // The microphone speaks at 0.5 s, the call at 4 s; each translation
        // comes 0.5 s later on its own output only.
        let mic = signals::concat(&[&silence(500), &speech(1_000), &silence(6_000)]);
        let call = signals::concat(&[&silence(4_000), &speech(1_000), &silence(2_000)]);
        let origin = Instant::now();
        let recorded = |samples: Vec<f32>| Recorded {
            samples,
            timeline: Some(Timeline::new(origin, Vec::new())),
            underrun: Some(0),
            glitched: None,
        };
        let sent = recorded(signals::concat(&[
            &silence(1_000),
            &speech(1_000),
            &silence(5_000),
        ]));
        let heard = recorded(signals::concat(&[
            &silence(4_500),
            &speech(1_000),
            &silence(1_500),
        ]));
        let collected = Collected {
            mic: &mic,
            call: CallAudio::File(&call),
            sent: &sent,
            heard: &heard,
            origin: Some(origin),
        };
        let measured = collected.measure();
        assert_eq!(measured.outbound.own.sentences.len(), 1);
        assert_eq!(measured.outbound.crossed, 0);
        assert_eq!(measured.inbound.own.sentences.len(), 1);
        assert_eq!(measured.inbound.crossed, 0);
        let delay = measured.inbound.own.sentences[0]
            .start_to_first()
            .expect("heard");
        assert!((delay - 0.5).abs() < 0.02, "{delay}");
        assert_eq!(measured.call_spans.len(), 1);
    }

    #[test]
    fn nothing_is_measured_before_the_files_started() {
        let recorded = Recorded::default();
        let collected = Collected {
            mic: &[],
            call: CallAudio::App(&recorded),
            sent: &recorded,
            heard: &recorded,
            origin: None,
        };
        let measured = collected.measure();
        assert!(measured.outbound.own.sentences.is_empty());
        assert!(measured.call_spans.is_empty());
    }
}
