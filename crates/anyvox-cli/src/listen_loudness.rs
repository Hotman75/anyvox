//! Loudness of what the user heard during `listen`, sentence by sentence,
//! against the file the application plays: with the gain compensated, the
//! translation keeps the original's loudness although the application is
//! lowered. What the engine captured is measured too, to see whether the
//! capture follows the application's volume (hypothesis H31). Only levels
//! in decibels come out.

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::segments::{SegmentRules, sound_segments};

use crate::sentences::{Span, pair};

/// A sound segment and its energy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    /// When it sounds.
    pub span: Span,
    sum_squares: f64,
    samples: usize,
}

/// Loudness of one translated sentence.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SentenceLoudness {
    /// When the original was captured.
    pub captured: Span,
    /// Loudness of the capture, dBFS.
    pub captured_db: f64,
    /// When its translation was heard.
    pub heard: Option<Span>,
    /// Loudness of what was heard, dBFS.
    pub heard_db: Option<f64>,
}

/// Root mean square in dBFS of `sum_squares` over `samples`.
fn db(sum_squares: f64, samples: usize) -> f64 {
    if samples == 0 || sum_squares <= 0.0 {
        return f64::NEG_INFINITY;
    }
    10.0 * (sum_squares / samples as f64).log10()
}

/// Sound segments of `samples`, timed by `at`.
pub fn segments(samples: &[f32], at: impl Fn(usize) -> f64) -> Vec<Segment> {
    let rules = SegmentRules::speech(INTERNAL_SAMPLE_RATE);
    sound_segments(samples, &rules)
        .into_iter()
        .map(|range| Segment {
            span: Span {
                start: at(range.start),
                end: at(range.end),
            },
            sum_squares: samples[range.clone()]
                .iter()
                .map(|s| f64::from(*s) * f64::from(*s))
                .sum(),
            samples: range.len(),
        })
        .collect()
}

/// Loudness of every segment taken together, dBFS (`None` without sound).
pub fn overall_db(segments: &[Segment]) -> Option<f64> {
    let samples: usize = segments.iter().map(|s| s.samples).sum();
    let sum: f64 = segments.iter().map(|s| s.sum_squares).sum();
    (samples > 0).then(|| db(sum, samples))
}

/// Pairs each captured sentence with what was heard after it and measures
/// both.
pub fn per_sentence(captured: &[Segment], heard: &[Segment]) -> Vec<SentenceLoudness> {
    let spoken: Vec<Span> = captured.iter().map(|s| s.span).collect();
    let answered: Vec<Span> = heard.iter().map(|s| s.span).collect();
    pair(&spoken, &answered)
        .sentences
        .iter()
        .zip(captured)
        .map(|(measure, segment)| {
            let heard_db = measure.heard.map(|span| {
                let inside: Vec<Segment> = heard
                    .iter()
                    .filter(|s| s.span.start >= span.start && s.span.end <= span.end)
                    .copied()
                    .collect();
                overall_db(&inside).unwrap_or(f64::NEG_INFINITY)
            });
            SentenceLoudness {
                captured: segment.span,
                captured_db: db(segment.sum_squares, segment.samples),
                heard: measure.heard,
                heard_db,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use anyvox_testkit::signals;

    use super::*;
    use crate::timeline::samples_to_seconds;

    const RATE: u32 = INTERNAL_SAMPLE_RATE;

    #[test]
    fn measures_the_loudness_of_each_sentence() {
        let silence = |ms| signals::silence(RATE, Duration::from_millis(ms));
        let loud = signals::sine(RATE, 300.0, 0.5, Duration::from_secs(1));
        let quiet = signals::sine(RATE, 300.0, 0.125, Duration::from_secs(1));
        let captured = signals::concat(&[&silence(500), &quiet, &silence(2_000)]);
        let heard = signals::concat(&[&silence(1_000), &loud, &silence(1_500)]);
        let captured = segments(&captured, samples_to_seconds);
        let heard = segments(&heard, samples_to_seconds);
        let sentences = per_sentence(&captured, &heard);
        assert_eq!(sentences.len(), 1);
        // A sine of amplitude A: RMS A/sqrt(2).
        let loud_db = 20.0 * (0.5_f64 / 2_f64.sqrt()).log10();
        let heard_db = sentences[0].heard_db.expect("heard");
        assert!((heard_db - loud_db).abs() < 0.2, "{heard_db}");
        assert!((sentences[0].captured_db - (loud_db - 12.04)).abs() < 0.2);
        assert!((overall_db(&heard).expect("sound") - loud_db).abs() < 0.2);
        assert_eq!(overall_db(&[]), None);
    }
}
