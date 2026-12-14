//! Measurements of a `listen` run, written as JSON for
//! `scripts/e2e-vm-listen.ps1`: the application's level (own, lowest, after
//! stopping, after quitting), when it was lowered against the translation,
//! the restore journal, and the loudness of each translated sentence.
//!
//! Levels, durations, counts and error codes only: never audio, translated
//! text or keys. Written by hand, like [`crate::metrics_json`].

use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use crate::listen_levels::LevelAnalysis;
use crate::listen_loudness::SentenceLoudness;
use anyvox_core::audio::playback_stats::PlaybackStats;

use crate::metrics_json::{number, optional, playback};

/// Everything measured during one `listen`.
#[derive(Clone, Debug, PartialEq)]
pub struct ListenMetrics {
    /// Latency injected by the fake server.
    pub injected_latency: Option<Duration>,
    /// Asked level of the original while the translation plays (share).
    pub depth: f32,
    /// Whether the run stopped while the application was lowered.
    pub stopped_while_lowered: bool,
    /// Seconds from translation on to the stop.
    pub stop_at: f64,
    /// The application's level before the run.
    pub own_level: Option<f32>,
    /// Its level shortly after translation was switched off.
    pub level_after_stop: Option<f32>,
    /// Its level after the engine quit.
    pub level_after_quit: Option<f32>,
    /// Entries left in the restore journal after quitting.
    pub journal_after: usize,
    /// Levels a killed earlier run left in the journal, set back before the
    /// own level was read.
    pub journal_recovered: usize,
    /// What the readings show.
    pub levels: LevelAnalysis,
    /// Connections the fake server received; `None` with the real service.
    pub sessions: Option<usize>,
    /// Error codes the engine reported (each once).
    pub errors: Vec<&'static str>,
    /// Latencies measured by the engine (inbound).
    pub engine_latencies: Vec<Duration>,
    /// Times the engine opened the application capture.
    pub capture_opened: usize,
    /// Samples the capture lost.
    pub capture_glitched_samples: u64,
    /// Samples the headphones' recording played as silence.
    pub underrun_samples: u64,
    /// Holes and stream ends of the translation's playback, as counted by
    /// the engine.
    pub playback: PlaybackStats,
    /// Loudness of the reference file's sound, dBFS.
    pub reference_db: Option<f64>,
    /// Loudness of each translated sentence.
    pub sentences: Vec<SentenceLoudness>,
}

impl ListenMetrics {
    /// The JSON document.
    pub fn to_json(&self) -> String {
        let level = |value: Option<f32>| optional(value.map(f64::from));
        let mut out = String::from("{\n");
        let _ = writeln!(out, "  \"mode\": \"listen\",");
        let _ = writeln!(
            out,
            "  \"injected_latency_ms\": {},",
            optional(self.injected_latency.map(|d| d.as_millis() as f64))
        );
        let _ = writeln!(out, "  \"depth\": {},", number(f64::from(self.depth)));
        let _ = writeln!(
            out,
            "  \"stopped_while_lowered\": {},",
            self.stopped_while_lowered
        );
        let _ = writeln!(out, "  \"stop_at_s\": {},", number(self.stop_at));
        let _ = writeln!(out, "  \"own_level\": {},", level(self.own_level));
        let _ = writeln!(
            out,
            "  \"level_after_stop\": {},",
            level(self.level_after_stop)
        );
        let _ = writeln!(
            out,
            "  \"level_after_quit\": {},",
            level(self.level_after_quit)
        );
        let _ = writeln!(out, "  \"journal_after\": {},", self.journal_after);
        let _ = writeln!(out, "  \"journal_recovered\": {},", self.journal_recovered);
        let _ = writeln!(out, "  \"readings\": {},", self.levels.readings);
        let _ = writeln!(out, "  \"min_level\": {},", level(self.levels.min_level));
        let _ = writeln!(out, "  \"min_factor\": {},", level(self.levels.min_factor));
        let _ = writeln!(
            out,
            "  \"lowered_outside_translation\": {},",
            self.levels.lowered_outside
        );
        let _ = writeln!(
            out,
            "  \"at_depth_ratio\": {},",
            optional(self.levels.at_depth_ratio)
        );
        let _ = writeln!(
            out,
            "  \"lowered_at_stop\": {},",
            self.levels.lowered_at_stop
        );
        let _ = writeln!(
            out,
            "  \"sessions\": {},",
            self.sessions
                .map_or_else(|| "null".to_owned(), |count| count.to_string())
        );
        let errors: Vec<String> = self.errors.iter().map(|c| format!("\"{c}\"")).collect();
        let _ = writeln!(out, "  \"errors\": [{}],", errors.join(", "));
        let latencies: Vec<String> = self
            .engine_latencies
            .iter()
            .map(|d| d.as_millis().to_string())
            .collect();
        let _ = writeln!(
            out,
            "  \"engine_latencies_ms\": [{}],",
            latencies.join(", ")
        );
        let _ = writeln!(out, "  \"capture_opened\": {},", self.capture_opened);
        let _ = writeln!(
            out,
            "  \"capture_glitched_samples\": {},",
            self.capture_glitched_samples
        );
        let _ = writeln!(out, "  \"underrun_samples\": {},", self.underrun_samples);
        let _ = writeln!(out, "  \"playback\": {},", playback(&self.playback));
        let _ = writeln!(out, "  \"reference_db\": {},", optional(self.reference_db));
        let sentences: Vec<String> = self.sentences.iter().map(sentence).collect();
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

fn sentence(loudness: &SentenceLoudness) -> String {
    let ms = |seconds: Option<f64>| optional(seconds.map(|s| s * 1000.0));
    format!(
        "    {{ \"captured_start_ms\": {}, \"captured_end_ms\": {}, \
         \"heard_start_ms\": {}, \"heard_end_ms\": {}, \
         \"captured_db\": {}, \"heard_db\": {} }}",
        number(loudness.captured.start * 1000.0),
        number(loudness.captured.end * 1000.0),
        ms(loudness.heard.map(|h| h.start)),
        ms(loudness.heard.map(|h| h.end)),
        number(loudness.captured_db),
        optional(loudness.heard_db),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentences::Span;

    #[test]
    fn writes_levels_and_sentences() {
        let metrics = ListenMetrics {
            injected_latency: None,
            depth: 0.25,
            stopped_while_lowered: true,
            stop_at: 5.5,
            own_level: Some(0.8),
            level_after_stop: Some(0.8),
            level_after_quit: Some(0.8),
            journal_after: 0,
            journal_recovered: 0,
            levels: LevelAnalysis {
                readings: 100,
                min_level: Some(0.2),
                min_factor: Some(0.25),
                lowered_outside: 0,
                at_depth_ratio: Some(1.0),
                lowered_at_stop: true,
            },
            sessions: Some(1),
            errors: vec![],
            engine_latencies: vec![Duration::from_millis(350)],
            capture_opened: 1,
            capture_glitched_samples: 0,
            underrun_samples: 0,
            playback: PlaybackStats::default(),
            reference_db: Some(-12.0),
            sentences: vec![SentenceLoudness {
                captured: Span {
                    start: 1.0,
                    end: 2.0,
                },
                captured_db: -24.0,
                heard: None,
                heard_db: None,
            }],
        };
        let json = metrics.to_json();
        for expected in [
            "\"mode\": \"listen\"",
            "\"injected_latency_ms\": null",
            "\"level_after_quit\": 0.800",
            "\"lowered_at_stop\": true",
            "\"engine_latencies_ms\": [350]",
            "\"captured_db\": -24.000",
            "\"heard_db\": null",
        ] {
            assert!(json.contains(expected), "{expected} missing from {json}");
        }
    }
}
