//! Pitch of a voice: enough to tell a deep one from a high one.

/// Samples compared with themselves (64 ms at 16 kHz).
const FRAME: usize = 1_024;
/// Samples between two frames.
const SHIFT: usize = 480;
/// Periods searched, in samples: 320 Hz down to 70 Hz. Shorter ones are nearly
/// always the ring of a vowel of a deep voice, or a noise. A voice that high
/// or higher may be measured an octave too low.
const PERIODS: std::ops::Range<usize> = 50..230;
/// Mean power under which there is nothing to measure.
const FAINT: f32 = 1e-6;
/// How alike two periods in a row must be.
const ALIKE: f32 = 0.6;

/// Pitch of `sound` (16 kHz) in hertz: the middle one of its voiced frames,
/// if it has some.
pub fn pitch(sound: &[f32]) -> Option<f32> {
    let mut found: Vec<f32> = sound
        .windows(FRAME)
        .step_by(SHIFT)
        .filter_map(period)
        .map(|period| 16_000.0 / period as f32)
        .collect();
    found.sort_by(f32::total_cmp);
    found.get(found.len() / 2).copied()
}

/// Samples after which `frame` first repeats itself: twice as long would do
/// as well, and is not the pitch.
fn period(frame: &[f32]) -> Option<usize> {
    let mean = frame.iter().sum::<f32>() / FRAME as f32;
    let frame: Vec<f32> = frame.iter().map(|sample| sample - mean).collect();
    let alike = |shift: usize| {
        let sum: f32 = frame[shift..].iter().zip(&frame).map(|(a, b)| a * b).sum();
        sum / (FRAME - shift) as f32
    };
    let power = alike(0);
    if power < FAINT {
        return None;
    }
    let likeness: Vec<f32> = PERIODS.map(alike).collect();
    // A sound is like itself a moment later: until that fades, nothing repeats.
    let fading = likeness.windows(2).take_while(|w| w[1] <= w[0]).count();
    let likeness = &likeness[fading..];
    let best = likeness.iter().copied().max_by(f32::total_cmp)?;
    if best <= ALIKE * power {
        return None;
    }
    let close = likeness.iter().position(|value| *value >= 0.9 * best)?;
    let rising = likeness[close..].windows(2).take_while(|w| w[1] > w[0]);
    Some(PERIODS.start + fading + close + rising.count())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pulses smoothed a little, `hertz` times a second.
    fn voice(hertz: f32) -> Vec<f32> {
        (0..4_000)
            .map(|n| {
                let turn = std::f32::consts::TAU * hertz * n as f32 / 16_000.0;
                0.1 * (turn.sin() + 0.5 * (2.0 * turn).sin() + 0.3 * (3.0 * turn).sin())
            })
            .collect()
    }

    #[test]
    fn deep_and_high_voices_are_measured() {
        for hertz in [100.0, 130.0, 220.0] {
            let found = pitch(&voice(hertz)).unwrap();
            assert!((found - hertz).abs() < 0.05 * hertz, "{hertz}: {found}");
        }
    }

    #[test]
    fn a_dull_deep_voice_is_not_measured_high() {
        // Hardly more than its fundamental: it fades slowly.
        let dull: Vec<f32> = (0..4_000)
            .map(|n| {
                let turn = std::f32::consts::TAU * 75.0 * n as f32 / 16_000.0;
                0.1 * (turn.sin() + 0.1 * (2.0 * turn).sin())
            })
            .collect();
        let found = pitch(&dull).unwrap();
        assert!((found - 75.0).abs() < 5.0, "{found}");
        // Nothing but the slow part of a noise.
        let slow: Vec<f32> = (0..4_000)
            .map(|n| 0.1 * (std::f32::consts::TAU * 30.0 * n as f32 / 16_000.0).sin())
            .collect();
        assert_eq!(pitch(&slow), None);
    }

    #[test]
    fn silence_and_short_sounds_have_none() {
        assert_eq!(pitch(&[0.0; 4_000]), None);
        assert_eq!(pitch(&voice(100.0)[..500]), None);
    }
}
