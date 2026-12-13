//! From the input file and what the call heard to per-sentence measures.
//!
//! Sentences are the sound segments of the input file, timed from its first
//! sample; heard segments are timed by the output's [`Timeline`] against the
//! same origin (the capture instant of the file's first sample).

use std::time::Instant;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_testkit::segments::{SegmentRules, sound_segments};

use crate::sentences::{Pairing, Span, pair};
use crate::timeline::{Timeline, samples_to_seconds};

/// Pairs the sentences of `input` with the segments of `heard`.
pub fn measure(input: &[f32], heard: &[f32], timeline: &Timeline, origin: Instant) -> Pairing {
    let rules = SegmentRules::speech(INTERNAL_SAMPLE_RATE);
    let spoken: Vec<Span> = sound_segments(input, &rules)
        .into_iter()
        .map(|range| Span {
            start: samples_to_seconds(range.start),
            end: samples_to_seconds(range.end),
        })
        .collect();
    let answered: Vec<Span> = sound_segments(heard, &rules)
        .into_iter()
        .map(|range| Span {
            start: timeline.seconds_from(origin, range.start),
            end: timeline.seconds_from(origin, range.end),
        })
        .collect();
    pair(&spoken, &answered)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use anyvox_testkit::signals;

    use super::*;

    const RATE: u32 = INTERNAL_SAMPLE_RATE;

    #[test]
    fn measures_a_delayed_copy() {
        let silence = |ms| signals::silence(RATE, Duration::from_millis(ms));
        let speech = signals::sine(RATE, 300.0, 0.5, Duration::from_secs(1));
        let input = signals::concat(&[&silence(500), &speech, &silence(1_500)]);
        // Heard from 200 ms before the file started, 700 ms later than
        // spoken: the copy starts 900 ms into the recording.
        let heard = signals::concat(&[&silence(1_400), &speech, &silence(500)]);
        let origin = Instant::now() + Duration::from_millis(200);
        let timeline = Timeline::new(origin - Duration::from_millis(200), Vec::new());

        let pairing = measure(&input, &heard, &timeline, origin);
        assert_eq!(pairing.stray, 0);
        assert_eq!(pairing.sentences.len(), 1);
        let sentence = pairing.sentences[0];
        let delay = sentence.start_to_first().expect("heard");
        assert!((delay - 0.7).abs() < 0.011, "{delay}");
        let end = sentence.end_to_last().expect("heard");
        assert!((end - 0.7).abs() < 0.011, "{end}");
        assert!((sentence.completeness() - 1.0).abs() < 0.02);
    }
}
