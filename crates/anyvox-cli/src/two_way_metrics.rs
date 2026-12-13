//! Measurements of a `two-way` run, written as JSON for
//! `scripts/e2e-vm-call.ps1`: one block per direction (sentences, latency,
//! completeness, cross-talk, holes) and the sessions and errors of the run.
//!
//! Counts, durations, ratios and error codes only: never audio, translated
//! text or keys. Written by hand, like [`crate::metrics_json`].

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use crate::cross_talk::DirectionPairing;
use crate::metrics_json::{number, optional, sentence};

/// What one direction did.
#[derive(Clone, Debug, PartialEq)]
pub struct DirectionMetrics {
    /// Length of what this direction heard (file or capture), in seconds.
    pub input_seconds: f64,
    /// Length of what its output recorded, in seconds.
    pub output_seconds: f64,
    /// Latencies measured by the engine for this direction.
    pub engine_latencies: Vec<Duration>,
    /// Translated blocks lost before playback.
    pub dropped_translation: u64,
    /// Captured chunks dropped before reaching the service.
    pub dropped_outgoing: u64,
    /// Blocks the session refused (sent again later).
    pub send_errors: u64,
    /// Samples the recording sink played as silence (recorded output only).
    pub underrun_samples: Option<u64>,
    /// Samples the capture or the cable recorder lost.
    pub capture_glitched_samples: Option<u64>,
    /// Sentences, what was heard for each, and cross-talk.
    pub pairing: DirectionPairing,
}

/// Everything measured during one `two-way`.
#[derive(Clone, Debug, PartialEq)]
pub struct TwoWayMetrics {
    /// `file` or `cable`: where what goes to the call was recorded.
    pub target: &'static str,
    /// `file` or `app`: where the other party's voice came from.
    pub call_source: &'static str,
    /// Latency injected by the fake server.
    pub injected_latency: Option<Duration>,
    /// Connections the fake server received (both directions).
    pub sessions: usize,
    /// Audio messages the fake server received.
    pub audio_messages: usize,
    /// Error codes the engine reported (each once).
    pub errors: Vec<&'static str>,
    /// Sounds captured from the call while our own translation played
    /// (none measured when the call is a file: nothing can echo into it).
    pub echo_in_capture: Option<usize>,
    /// Times the engine opened the application capture (`app` only).
    pub capture_opened: Option<usize>,
    /// Microphone to the call.
    pub outbound: DirectionMetrics,
    /// Call to the user.
    pub inbound: DirectionMetrics,
}

impl TwoWayMetrics {
    /// The JSON document.
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\n");
        let _ = writeln!(out, "  \"mode\": \"call\",");
        let _ = writeln!(out, "  \"target\": \"{}\",", self.target);
        let _ = writeln!(out, "  \"call_source\": \"{}\",", self.call_source);
        let _ = writeln!(
            out,
            "  \"injected_latency_ms\": {},",
            optional(self.injected_latency.map(|d| d.as_millis() as f64))
        );
        let _ = writeln!(out, "  \"sessions\": {},", self.sessions);
        let _ = writeln!(out, "  \"audio_messages\": {},", self.audio_messages);
        let errors: Vec<String> = self.errors.iter().map(|c| format!("\"{c}\"")).collect();
        let _ = writeln!(out, "  \"errors\": [{}],", errors.join(", "));
        let _ = writeln!(
            out,
            "  \"echo_in_capture\": {},",
            whole(self.echo_in_capture)
        );
        let _ = writeln!(out, "  \"capture_opened\": {},", whole(self.capture_opened));
        let _ = writeln!(out, "  \"outbound\": {},", direction(&self.outbound));
        let _ = writeln!(out, "  \"inbound\": {}", direction(&self.inbound));
        out.push_str("}\n");
        out
    }

    /// Writes the JSON document to `path`.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.to_json())
    }
}

/// A count as a JSON integer, or `null`.
fn whole<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "null".to_owned(), |n| n.to_string())
}

fn direction(metrics: &DirectionMetrics) -> String {
    let latencies: Vec<String> = metrics
        .engine_latencies
        .iter()
        .map(|latency| latency.as_millis().to_string())
        .collect();
    let sentences: Vec<String> = metrics
        .pairing
        .own
        .sentences
        .iter()
        .map(|measure| format!("  {}", sentence(measure)))
        .collect();
    format!(
        "{{\n    \"input_seconds\": {},\n    \"output_seconds\": {},\n    \
         \"engine_latencies_ms\": [{}],\n    \"dropped_translation\": {},\n    \
         \"dropped_outgoing\": {},\n    \"send_errors\": {},\n    \
         \"underrun_samples\": {},\n    \"capture_glitched_samples\": {},\n    \
         \"stray_heard_segments\": {},\n    \"crossed_sentences\": {},\n    \
         \"sentences\": [\n{}\n    ]\n  }}",
        number(metrics.input_seconds),
        number(metrics.output_seconds),
        latencies.join(", "),
        metrics.dropped_translation,
        metrics.dropped_outgoing,
        metrics.send_errors,
        whole(metrics.underrun_samples),
        whole(metrics.capture_glitched_samples),
        metrics.pairing.own.stray,
        metrics.pairing.crossed,
        sentences.join(",\n"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentences::{Pairing, SentenceMeasure, Span};

    fn direction_metrics(crossed: usize) -> DirectionMetrics {
        DirectionMetrics {
            input_seconds: 10.0,
            output_seconds: 12.0,
            engine_latencies: vec![Duration::from_millis(400)],
            dropped_translation: 0,
            dropped_outgoing: 0,
            send_errors: 1,
            underrun_samples: Some(0),
            capture_glitched_samples: None,
            pairing: DirectionPairing {
                own: Pairing {
                    sentences: vec![SentenceMeasure {
                        spoken: Span {
                            start: 1.0,
                            end: 2.0,
                        },
                        heard: Some(Span {
                            start: 1.5,
                            end: 2.5,
                        }),
                    }],
                    stray: 0,
                },
                crossed,
            },
        }
    }

    #[test]
    fn writes_both_directions() {
        let metrics = TwoWayMetrics {
            target: "file",
            call_source: "app",
            injected_latency: Some(Duration::from_millis(300)),
            sessions: 2,
            audio_messages: 80,
            errors: vec![],
            echo_in_capture: Some(0),
            capture_opened: Some(1),
            outbound: direction_metrics(0),
            inbound: direction_metrics(2),
        };
        let json = metrics.to_json();
        for expected in [
            "\"mode\": \"call\"",
            "\"call_source\": \"app\"",
            "\"sessions\": 2",
            "\"errors\": []",
            "\"capture_opened\": 1",
            "\"echo_in_capture\": 0",
            "\"crossed_sentences\": 2",
            "\"engine_latencies_ms\": [400]",
            "\"start_to_first_ms\": 500.000",
            "\"capture_glitched_samples\": null",
        ] {
            assert!(json.contains(expected), "{expected} missing from {json}");
        }
        assert!(!json.contains(",\n  }"), "no trailing comma: {json}");
        assert!(!json.contains(",\n    ]"), "no trailing comma: {json}");
    }
}
