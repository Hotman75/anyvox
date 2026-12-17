//! Level of the voices: the model gives them an arbitrary one.

/// Keeps the gains finite when a voice is silent or both are alike.
const RIDGE_RATIO: f64 = 1e-4;

/// Applies to the two voices the gains whose sum rebuilds best (least
/// squares) what was heard.
pub fn match_heard(voices: &mut [Vec<f32>; 2], heard: &[f32]) {
    let [a, b] = voices;
    let (aa, bb, ab) = (dot(a, a), dot(b, b), dot(a, b));
    let ridge = RIDGE_RATIO * (aa + bb) + 1e-12;
    let (aa, bb) = (aa + ridge, bb + ridge);
    let (ax, bx) = (dot(a, heard), dot(b, heard));
    let det = aa * bb - ab * ab;
    let gains = [(ax * bb - bx * ab) / det, (bx * aa - ax * ab) / det];
    for (voice, gain) in voices.iter_mut().zip(gains) {
        voice.iter_mut().for_each(|s| *s *= gain as f32);
    }
}

fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| f64::from(*a) * f64::from(*b))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(step: f32, amplitude: f32) -> Vec<f32> {
        (0..4_000)
            .map(|n| amplitude * (step * n as f32).sin())
            .collect()
    }

    #[test]
    fn voices_come_back_to_the_level_heard() {
        let (first, second) = (tone(0.11, 0.3), tone(0.37, 0.1));
        let heard: Vec<f32> = first.iter().zip(&second).map(|(a, b)| a + b).collect();
        let mut voices = [tone(0.11, 4.0), tone(0.37, 2.0)];
        match_heard(&mut voices, &heard);
        for (voice, expected) in voices.iter().zip([first, second]) {
            for (got, want) in voice.iter().zip(expected) {
                assert!((got - want).abs() < 2e-3, "{got} {want}");
            }
        }
    }

    #[test]
    fn silent_or_identical_voices_stay_finite() {
        for mut voices in [
            [vec![0.0; 4_000], vec![0.0; 4_000]],
            [tone(0.1, 1.0), tone(0.1, 1.0)],
        ] {
            match_heard(&mut voices, &tone(0.1, 0.5));
            assert!(voices.iter().flatten().all(|s| s.is_finite()));
        }
    }
}
