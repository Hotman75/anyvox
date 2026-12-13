//! What the echo comparison keeps of each 10 ms block: its level and its
//! brightness.
//!
//! The level alone follows the syllables, and two voices taking turns have
//! syllables alike. The brightness (RMS of the sample-to-sample difference
//! over the RMS) does not depend on the volume and follows the pitch and
//! timbre: a copy of our audio keeps it (shifted by a constant when the
//! call path tilts the spectrum), another voice does not.

/// Level and brightness of one block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BlockFeatures {
    /// Linear RMS.
    pub level: f32,
    /// RMS of the first difference over the RMS; 0 when unknown (silence,
    /// or only a level was given).
    pub brightness: f32,
}

impl BlockFeatures {
    /// Features of `samples`.
    pub fn measure(samples: &[f32]) -> Self {
        if samples.is_empty() {
            return Self::default();
        }
        let mut energy = 0.0_f32;
        let mut change = 0.0_f32;
        let mut previous = samples[0];
        for sample in samples {
            let s = if sample.is_finite() { *sample } else { 0.0 };
            energy += s * s;
            change += (s - previous) * (s - previous);
            previous = s;
        }
        let count = samples.len() as f32;
        let level = (energy / count).sqrt();
        let brightness = if energy > f32::EPSILON {
            (change / energy).sqrt()
        } else {
            0.0
        };
        Self { level, brightness }
    }

    /// A level without brightness (compared on level only).
    pub fn level_only(level: f32) -> Self {
        let level = if level.is_finite() {
            level.max(0.0)
        } else {
            0.0
        };
        Self {
            level,
            brightness: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(frequency: f32, amplitude: f32) -> Vec<f32> {
        (0..480)
            .map(|n| amplitude * (std::f32::consts::TAU * frequency * n as f32 / 48_000.0).sin())
            .collect()
    }

    #[test]
    fn brightness_ignores_the_volume_and_follows_the_pitch() {
        let low = BlockFeatures::measure(&sine(150.0, 0.5));
        let quiet = BlockFeatures::measure(&sine(150.0, 0.05));
        let high = BlockFeatures::measure(&sine(300.0, 0.5));
        assert!((low.level - 0.5 / 2.0_f32.sqrt()).abs() < 0.01, "{low:?}");
        assert!((low.brightness - quiet.brightness).abs() < 1e-4);
        assert!((high.brightness / low.brightness - 2.0).abs() < 0.05);
    }

    #[test]
    fn silence_has_no_brightness() {
        assert_eq!(
            BlockFeatures::measure(&[0.0; 480]),
            BlockFeatures::default()
        );
        assert_eq!(BlockFeatures::level_only(f32::NAN).level, 0.0);
    }
}
