//! Measurements of a `run`, written as JSON for `scripts/e2e-vm.ps1`.
//!
//! Counts, durations, ratios and error codes only: never audio, translated
//! text or keys. Written by hand (numbers and fixed identifiers need no
//! escaping), so the console takes no JSON dependency.

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use anyvox_core::audio::playback_stats::PlaybackStats;

use crate::sentences::{Pairing, SentenceMeasure};

/// Everything measured during one `run`.
#[derive(Clone, Debug, PartialEq)]
pub struct RunMetrics {
    /// `file` or `cable`.
    pub target: &'static str,
    /// Latency injected by the fake server.
    pub injected_latency: Option<Duration>,
    /// Largest random delay of each answer block injected by the fake server.
    pub injected_jitter: Option<Duration>,
    /// Whether the real service answered (`--free-key`).
    pub real_service: bool,
    /// Length of the input file, in seconds.
    pub input_seconds: f64,
    /// Length of what was heard, in seconds.
    pub output_seconds: f64,
    /// Connections the fake server received.
    pub sessions: usize,
    /// Audio messages the fake server received.
    pub audio_messages: usize,
    /// `audioStreamEnd` messages the fake server received.
    pub stream_ends: usize,
    /// Latencies measured by the engine (speech onset to first sound).
    pub engine_latencies: Vec<Duration>,
    /// Error codes the engine reported (each once).
    pub errors: Vec<&'static str>,
    /// Translated blocks lost before playback.
    pub dropped_translation: u64,
    /// Captured chunks dropped before reaching the service.
    pub dropped_outgoing: u64,
    /// Blocks the session refused (sent again later).
    pub send_errors: u64,
    /// Holes and stream ends of the playback, as counted by the engine.
    pub playback: PlaybackStats,
    /// Samples the recording sink played as silence (file target only).
    pub underrun_samples: Option<u64>,
    /// Samples the cable capture lost (cable target only).
    pub capture_glitched_samples: Option<u64>,
    /// Sentences of the input and what was heard for each.
    pub pairing: Pairing,
    /// Playback backlog sampled during the run: seconds from the file's
    /// first sample, backlog then.
    pub backlog_trace: Vec<(f64, Duration)>,
}

impl RunMetrics {
    /// The JSON document.
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\n");
        field(&mut out, "target", &format!("\"{}\"", self.target));
        field(
            &mut out,
            "injected_latency_ms",
            &optional(self.injected_latency.map(|d| d.as_millis() as f64)),
        );
        field(
            &mut out,
            "injected_jitter_ms",
            &optional(self.injected_jitter.map(|d| d.as_millis() as f64)),
        );
        field(&mut out, "real_service", &self.real_service.to_string());
        field(&mut out, "input_seconds", &number(self.input_seconds));
        field(&mut out, "output_seconds", &number(self.output_seconds));
        field(&mut out, "sessions", &self.sessions.to_string());
        field(&mut out, "audio_messages", &self.audio_messages.to_string());
        field(&mut out, "stream_ends", &self.stream_ends.to_string());
        let latencies: Vec<String> = self
            .engine_latencies
            .iter()
            .map(|latency| latency.as_millis().to_string())
            .collect();
        field(
            &mut out,
            "engine_latencies_ms",
            &format!("[{}]", latencies.join(", ")),
        );
        let errors: Vec<String> = self
            .errors
            .iter()
            .map(|code| format!("\"{code}\""))
            .collect();
        field(&mut out, "errors", &format!("[{}]", errors.join(", ")));
        field(
            &mut out,
            "dropped_translation",
            &self.dropped_translation.to_string(),
        );
        field(
            &mut out,
            "dropped_outgoing",
            &self.dropped_outgoing.to_string(),
        );
        field(&mut out, "send_errors", &self.send_errors.to_string());
        field(&mut out, "playback", &playback(&self.playback));
        field(
            &mut out,
            "underrun_samples",
            &optional(self.underrun_samples.map(|n| n as f64)),
        );
        field(
            &mut out,
            "capture_glitched_samples",
            &optional(self.capture_glitched_samples.map(|n| n as f64)),
        );
        field(
            &mut out,
            "stray_heard_segments",
            &self.pairing.stray.to_string(),
        );
        let trace: Vec<String> = self
            .backlog_trace
            .iter()
            .map(|(at, backlog)| format!("[{}, {}]", number(*at), backlog.as_millis()))
            .collect();
        field(
            &mut out,
            "backlog_trace_s_ms",
            &format!("[{}]", trace.join(", ")),
        );
        let sentences: Vec<String> = self.pairing.sentences.iter().map(sentence).collect();
        let _ = write!(
            out,
            "  \"sentences\": [\n{}\n  ]\n}}\n",
            sentences.join(",\n")
        );
        out
    }

    /// Writes the JSON document to `path`.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        std::fs::write(path, self.to_json())
    }
}

pub(crate) fn field(out: &mut String, name: &str, value: &str) {
    let _ = writeln!(out, "  \"{name}\": {value},");
}

pub(crate) fn sentence(measure: &SentenceMeasure) -> String {
    let ms = |seconds: Option<f64>| optional(seconds.map(|s| s * 1000.0));
    format!(
        "    {{ \"spoken_start_ms\": {}, \"spoken_end_ms\": {}, \
         \"heard_start_ms\": {}, \"heard_end_ms\": {}, \
         \"start_to_first_ms\": {}, \"end_to_first_ms\": {}, \
         \"end_to_last_ms\": {}, \"completeness\": {} }}",
        number(measure.spoken.start * 1000.0),
        number(measure.spoken.end * 1000.0),
        ms(measure.heard.map(|h| h.start)),
        ms(measure.heard.map(|h| h.end)),
        ms(measure.start_to_first()),
        ms(measure.end_to_first()),
        ms(measure.end_to_last()),
        number(measure.completeness()),
    )
}

pub(crate) fn playback(stats: &PlaybackStats) -> String {
    format!(
        "{{ \"gaps\": {}, \"gap_ms\": {}, \"stream_ends\": {}, \"early_stream_ends\": {} }}",
        stats.gaps, stats.gap_ms, stats.stream_ends, stats.early_stream_ends
    )
}

/// A finite number with three decimals; `null` otherwise.
pub(crate) fn number(value: f64) -> String {
    if value.is_finite() {
        format!("{value:.3}")
    } else {
        "null".to_owned()
    }
}

pub(crate) fn optional(value: Option<f64>) -> String {
    value.map_or_else(|| "null".to_owned(), number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentences::Span;

    fn metrics() -> RunMetrics {
        RunMetrics {
            target: "file",
            injected_latency: Some(Duration::from_millis(300)),
            injected_jitter: Some(Duration::from_millis(150)),
            real_service: false,
            input_seconds: 12.5,
            output_seconds: 16.0,
            sessions: 1,
            audio_messages: 40,
            stream_ends: 3,
            engine_latencies: vec![Duration::from_millis(420), Duration::from_millis(510)],
            errors: vec!["internal"],
            dropped_translation: 0,
            dropped_outgoing: 0,
            send_errors: 2,
            playback: PlaybackStats {
                gaps: 3,
                gap_ms: 240,
                stream_ends: 4,
                early_stream_ends: 1,
            },
            underrun_samples: None,
            capture_glitched_samples: Some(0),
            pairing: Pairing {
                sentences: vec![
                    SentenceMeasure {
                        spoken: Span {
                            start: 1.0,
                            end: 2.0,
                        },
                        heard: Some(Span {
                            start: 1.4,
                            end: 2.45,
                        }),
                    },
                    SentenceMeasure {
                        spoken: Span {
                            start: 5.0,
                            end: 6.0,
                        },
                        heard: None,
                    },
                ],
                stray: 0,
            },
            backlog_trace: vec![
                (0.5, Duration::from_millis(0)),
                (0.6, Duration::from_millis(1250)),
            ],
        }
    }

    #[test]
    fn writes_every_field() {
        let json = metrics().to_json();
        for expected in [
            "\"target\": \"file\"",
            "\"injected_latency_ms\": 300.000",
            "\"engine_latencies_ms\": [420, 510]",
            "\"errors\": [\"internal\"]",
            "\"underrun_samples\": null",
            "\"capture_glitched_samples\": 0.000",
            "\"send_errors\": 2",
            "\"injected_jitter_ms\": 150.000",
            "\"playback\": { \"gaps\": 3, \"gap_ms\": 240, \"stream_ends\": 4, \"early_stream_ends\": 1 }",
            "\"start_to_first_ms\": 400.000",
            "\"end_to_last_ms\": 450.000",
            "\"completeness\": 1.050",
            "\"heard_start_ms\": null",
            "\"completeness\": 0.000",
            "\"backlog_trace_s_ms\": [[0.500, 0], [0.600, 1250]]",
        ] {
            assert!(json.contains(expected), "{expected} missing from {json}");
        }
        assert!(json.trim_end().ends_with('}'));
        assert!(!json.contains(",\n  ]"), "no trailing comma: {json}");
    }

    #[test]
    fn non_finite_numbers_are_null() {
        assert_eq!(number(f64::NAN), "null");
        assert_eq!(optional(None), "null");
        assert_eq!(optional(Some(1.5)), "1.500");
    }
}
