//! Locating stretches of sound in a signal (sentences in a test file, or
//! answers in what a call heard), for end-to-end measurements.
//!
//! The signal is cut into frames; a frame is loud when its RMS reaches the
//! threshold. Loud frames separated by less than the bridging gap belong to
//! the same segment (pauses between syllables), and segments shorter than
//! the minimum length are dropped (clicks). Only sample positions come out,
//! never audio.

use std::ops::Range;

/// How [`sound_segments`] cuts a signal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentRules {
    /// Frame length in samples.
    pub frame: usize,
    /// RMS from which a frame is loud.
    pub threshold: f32,
    /// Quiet stretches shorter than this (in samples) do not split a segment.
    pub bridge: usize,
    /// Segments shorter than this (in samples) are dropped.
    pub min_len: usize,
}

impl SegmentRules {
    /// Rules for `sample_rate`: 10 ms frames, RMS threshold 0.02, pauses
    /// under 400 ms bridged, segments under 50 ms dropped.
    pub fn speech(sample_rate: u32) -> Self {
        let ms = |n: usize| sample_rate as usize * n / 1000;
        Self {
            frame: ms(10).max(1),
            threshold: 0.02,
            bridge: ms(400),
            min_len: ms(50),
        }
    }
}

/// Sample ranges of the sound segments of `samples`, in order. Bounds are
/// frame-aligned (the last frame may be shorter).
pub fn sound_segments(samples: &[f32], rules: &SegmentRules) -> Vec<Range<usize>> {
    let frame = rules.frame.max(1);
    let mut segments: Vec<Range<usize>> = Vec::new();
    for (index, chunk) in samples.chunks(frame).enumerate() {
        if frame_rms(chunk) < rules.threshold {
            continue;
        }
        let start = index * frame;
        let end = start + chunk.len();
        match segments.last_mut() {
            Some(last) if start - last.end < rules.bridge => last.end = end,
            _ => segments.push(start..end),
        }
    }
    segments.retain(|segment| segment.len() >= rules.min_len);
    segments
}

fn frame_rms(chunk: &[f32]) -> f32 {
    if chunk.is_empty() {
        return 0.0;
    }
    let energy: f32 = chunk.iter().map(|s| s * s).sum();
    (energy / chunk.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> SegmentRules {
        SegmentRules {
            frame: 10,
            threshold: 0.1,
            bridge: 30,
            min_len: 20,
        }
    }

    fn signal(parts: &[(usize, f32)]) -> Vec<f32> {
        parts
            .iter()
            .flat_map(|&(len, value)| std::iter::repeat_n(value, len))
            .collect()
    }

    #[test]
    fn finds_segments_and_bridges_short_pauses() {
        // Sound 20..60, pause of 20 (bridged), sound 80..100, long pause,
        // sound 200..250.
        let s = signal(&[
            (20, 0.0),
            (40, 0.5),
            (20, 0.0),
            (20, 0.5),
            (100, 0.0),
            (50, -0.5),
        ]);
        assert_eq!(sound_segments(&s, &rules()), vec![20..100, 200..250]);
    }

    #[test]
    fn drops_clicks_and_quiet_signals() {
        let s = signal(&[(50, 0.0), (10, 0.9), (50, 0.0), (100, 0.05)]);
        assert!(sound_segments(&s, &rules()).is_empty());
        assert!(sound_segments(&[], &rules()).is_empty());
    }

    #[test]
    fn speech_rules_follow_the_rate() {
        let rules = SegmentRules::speech(48_000);
        assert_eq!(rules.frame, 480);
        assert_eq!(rules.bridge, 19_200);
        assert_eq!(rules.min_len, 2_400);
    }
}
