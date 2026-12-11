//! Locating the start of sound in a signal (for latency measurements).

/// Index of the first sample whose magnitude reaches `threshold`, if any.
pub fn first_onset(samples: &[f32], threshold: f32) -> Option<usize> {
    samples.iter().position(|s| s.abs() >= threshold)
}

/// Index of the first sample at or after `from` whose magnitude reaches
/// `threshold`, if any.
pub fn next_onset(samples: &[f32], from: usize, threshold: f32) -> Option<usize> {
    samples
        .get(from..)
        .and_then(|rest| first_onset(rest, threshold))
        .map(|i| i + from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_first_and_next_onsets() {
        let s = [0.0, 0.01, -0.3, 0.0, 0.5];
        assert_eq!(first_onset(&s, 0.1), Some(2));
        assert_eq!(next_onset(&s, 3, 0.1), Some(4));
        assert_eq!(next_onset(&s, 9, 0.1), None);
        assert_eq!(first_onset(&s, 0.9), None);
    }
}
