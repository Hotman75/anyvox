//! Signal measurements and assertions for tests. A NaN or infinite sample
//! always fails the assertions.

/// Largest absolute sample value; 0 for an empty signal, NaN if any sample
/// is NaN.
pub fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |max: f32, s| {
        if s.is_nan() || max.is_nan() {
            f32::NAN
        } else {
            max.max(s.abs())
        }
    })
}

/// Root mean square; 0 for an empty signal.
pub fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let energy: f64 = samples.iter().map(|s| f64::from(*s).powi(2)).sum();
    (energy / samples.len() as f64).sqrt() as f32
}

/// Panics if any sample is NaN or infinite.
#[track_caller]
pub fn assert_finite(samples: &[f32]) {
    if let Some(i) = samples.iter().position(|s| !s.is_finite()) {
        panic!("signal not finite at sample {i}");
    }
}

/// Panics unless every sample is finite and stays within `max_abs`.
#[track_caller]
pub fn assert_silent(samples: &[f32], max_abs: f32) {
    assert_finite(samples);
    if let Some(i) = samples.iter().position(|s| s.abs() > max_abs) {
        panic!("signal not silent: sample {i} exceeds {max_abs}");
    }
}

/// Panics unless both signals have the same length and differ by at most
/// `tolerance` at every sample; a NaN on either side counts as a difference.
#[track_caller]
pub fn assert_samples_close(actual: &[f32], expected: &[f32], tolerance: f32) {
    assert_eq!(actual.len(), expected.len(), "signal lengths differ");
    if let Some(i) = actual.iter().zip(expected).position(|(a, e)| {
        let diff = (a - e).abs();
        diff.is_nan() || diff > tolerance
    }) {
        panic!("signals differ at sample {i} by more than {tolerance}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures() {
        assert_eq!(peak(&[]), 0.0);
        assert_eq!(rms(&[]), 0.0);
        assert_eq!(peak(&[0.1, -0.7, 0.3]), 0.7);
        assert!(peak(&[0.1, f32::NAN, 0.3]).is_nan());
        assert!((rms(&[1.0, -1.0]) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn accepts_silence_and_close_signals() {
        assert_silent(&[0.0, 1e-5], 1e-4);
        assert_samples_close(&[0.5, 0.25], &[0.5001, 0.25], 1e-3);
        assert_finite(&[0.0, -1.0]);
    }

    #[test]
    #[should_panic(expected = "not silent")]
    fn rejects_sound() {
        assert_silent(&[0.0, 0.2], 0.01);
    }

    #[test]
    #[should_panic(expected = "not finite at sample 1")]
    fn silence_rejects_nan() {
        assert_silent(&[0.0, f32::NAN], 0.01);
    }

    #[test]
    #[should_panic(expected = "not finite at sample 0")]
    fn rejects_infinity() {
        assert_finite(&[f32::INFINITY]);
    }

    #[test]
    #[should_panic(expected = "differ at sample 1")]
    fn rejects_different_signals() {
        assert_samples_close(&[0.0, 0.2], &[0.0, 0.0], 0.01);
    }

    #[test]
    #[should_panic(expected = "differ at sample 0")]
    fn closeness_rejects_nan() {
        assert_samples_close(&[f32::NAN], &[f32::NAN], 1.0);
    }
}
