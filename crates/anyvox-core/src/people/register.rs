//! Whether a person has a deep or a high voice, from their first prints:
//! their translation keeps the voice chosen from it, so it is worth a short
//! wait.

use crate::ports::voice_print::{BETWEEN_VOICES, HowHigh, VoicePrint};

/// Prints always enough to tell (2 s of speech).
const ENOUGH: usize = 8;
/// Prints enough when the voice is clearly one or the other.
const ENOUGH_IF_CLEAR: usize = 4;
/// Score from which it is, either way.
const CLEAR: f32 = 0.8;
/// Octaves counted at most: further, the pitch is measured wrong more often
/// than the voice is that high or deep.
const MOST_OCTAVES: f32 = 0.5;
/// Prints until one holds nothing of who spoke before (each is made from the
/// last 1.5 s).
const BLENDED: usize = 6;

/// What was heard of one person's voice.
#[derive(Clone, Debug)]
pub struct Register {
    how_high: HowHigh,
    sum: Vec<f32>,
    pitches: Vec<f32>,
    prints: usize,
    /// Whether someone else was heard before.
    follows: bool,
}

impl Register {
    /// What is known from `prints`, all of the same person; `follows` when
    /// someone else was heard before them.
    pub fn of(prints: &[VoicePrint], follows: bool, how_high: HowHigh) -> Self {
        let mut register = Self {
            how_high,
            sum: Vec::new(),
            pitches: Vec::new(),
            prints: 0,
            follows,
        };
        for print in prints {
            register.add(print);
        }
        register
    }

    /// Takes one more print of the person.
    pub fn add(&mut self, print: &VoicePrint) {
        self.prints += 1;
        // Their first prints count for the part that is theirs. The pitch is
        // that of the last quarter of a second only.
        let share = match self.follows {
            true => (self.prints as f32 / BLENDED as f32).min(1.0),
            false => 1.0,
        };
        self.sum.resize(print.values.len(), 0.0);
        for (total, value) in self.sum.iter_mut().zip(&print.values) {
            *total += value * share;
        }
        self.pitches.extend(print.pitch);
    }

    /// Whether more prints would hardly change [`Register::is_high`].
    pub fn is_settled(&self) -> bool {
        self.prints >= ENOUGH || (self.prints >= ENOUGH_IF_CLEAR && self.score().abs() >= CLEAR)
    }

    /// Whether the person said enough to be given a voice for good when
    /// waiting for more would take too long.
    pub fn is_enough(&self) -> bool {
        self.prints >= ENOUGH_IF_CLEAR
    }

    /// Whether the voice is high rather than deep, as far as is known.
    pub fn is_high(&self) -> bool {
        self.score() > 0.0
    }

    /// Above zero for a high voice.
    fn score(&self) -> f32 {
        let norm = self.sum.iter().map(|v| v * v).sum::<f32>().sqrt();
        let mean: Vec<f32> = self
            .sum
            .iter()
            .map(|v| v / norm.max(f32::EPSILON))
            .collect();
        let mut pitches = self.pitches.clone();
        pitches.sort_by(f32::total_cmp);
        let octaves = pitches
            .get(pitches.len() / 2)
            .map_or(0.0, |pitch| (pitch / BETWEEN_VOICES).log2())
            .clamp(-MOST_OCTAVES, MOST_OCTAVES);
        (self.how_high)(&mean, octaves)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints of two numbers: the second over the first is how high it is.
    fn print(high: f32, pitch: Option<f32>) -> VoicePrint {
        let norm = (1.0 + high * high).sqrt();
        VoicePrint {
            values: vec![1.0 / norm, high / norm],
            level: 0.1,
            pitch,
        }
    }

    fn how_high(mean: &[f32], octaves: f32) -> f32 {
        mean[1] / mean[0] + octaves
    }

    fn heard(prints: usize, high: f32, pitch: Option<f32>) -> Register {
        Register::of(&vec![print(high, pitch); prints], false, how_high)
    }

    #[test]
    fn the_prints_and_the_pitch_both_count() {
        assert!(heard(6, 0.3, None).is_high());
        assert!(!heard(6, -0.3, None).is_high());
        assert!(heard(6, 0.0, Some(220.0)).is_high());
        assert!(!heard(6, 0.0, Some(110.0)).is_high());
        // A man speaking rather high, a woman rather low.
        assert!(!heard(6, -0.4, Some(190.0)).is_high());
        assert!(heard(6, 0.4, Some(145.0)).is_high());
    }

    #[test]
    fn the_voice_heard_before_does_not_pass_for_theirs() {
        // A woman answering a man: her first prints still hold his voice.
        let prints = [-4.6, -3.1, -1.5, 0.3, 0.4, 0.5, 0.5, 0.5].map(|high| print(high, None));
        assert!(!Register::of(&prints, false, how_high).is_high());
        assert!(Register::of(&prints, true, how_high).is_high());
    }

    #[test]
    fn a_clear_voice_is_told_sooner() {
        assert!(!heard(3, 2.0, None).is_settled());
        assert!(heard(4, 2.0, None).is_settled());
        assert!(heard(4, -2.0, None).is_settled());
        assert!(!heard(7, 0.1, None).is_settled());
        assert!(heard(8, 0.1, None).is_settled());
    }
}
