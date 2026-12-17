//! Windows joined into two continuous voices.
//!
//! The model hears a sliding window of [`WINDOW`] samples, moved by
//! [`HOP`] each time; only the part before the last [`AHEAD`] samples is
//! used, the model being less sure at the very end. The model does not know
//! which voice is which from a window to the next: they are put in the
//! order that continues best what was already given out.

use crate::level;
use crate::model::{ModelError, TwoVoices};

/// Samples per millisecond at the model's rate (16 kHz).
const PER_MS: usize = 16;

/// Sound the model hears at once (1.5 s).
pub const WINDOW: usize = 1_500 * PER_MS;

/// New sound between two computations (250 ms).
pub const HOP: usize = 250 * PER_MS;

/// Sound heard after the part given out (50 ms).
pub const AHEAD: usize = 50 * PER_MS;

/// Cross-fade between two windows (10 ms).
pub const FADE: usize = 10 * PER_MS;

/// Start of the part a window adds to the voices.
const FRESH: usize = WINDOW - AHEAD - HOP;

/// Peak under which new sound is silence (-60 dBFS): nothing to compute.
const SILENCE_PEAK: f32 = 1e-3;

/// Mean square under which what was given out says nothing about which
/// voice is which.
const QUIET_POWER: f64 = 1e-6;

/// The two voices, window after window.
#[derive(Debug)]
pub struct Stitcher<M> {
    model: M,
    /// Last window heard.
    heard: Vec<f32>,
    /// Voices decided so far, aligned with `heard`.
    given: [Vec<f32>; 2],
}

impl<M: TwoVoices> Stitcher<M> {
    /// Silence so far.
    pub fn new(model: M) -> Self {
        Self {
            model,
            heard: vec![0.0; WINDOW],
            given: [vec![0.0; WINDOW], vec![0.0; WINDOW]],
        }
    }

    /// Takes the next [`HOP`] samples heard and gives the next [`HOP`] of
    /// each voice, [`AHEAD`] + [`FADE`] samples behind.
    pub fn step(&mut self, fresh: &[f32]) -> Result<[&[f32]; 2], ModelError> {
        debug_assert_eq!(fresh.len(), HOP);
        for buffer in self.given.iter_mut().chain([&mut self.heard]) {
            buffer.copy_within(HOP.., 0);
        }
        self.heard[WINDOW - HOP..].copy_from_slice(fresh);
        let voices = self.next_voices()?;
        for (given, voice) in self.given.iter_mut().zip(&voices) {
            for index in 0..FADE {
                let at = FRESH - FADE + index;
                let ratio = (index + 1) as f32 / (FADE + 1) as f32;
                given[at] += (voice[at] - given[at]) * ratio;
            }
            given[FRESH..FRESH + HOP].copy_from_slice(&voice[FRESH..FRESH + HOP]);
        }
        Ok(self
            .given
            .each_ref()
            .map(|given| &given[FRESH - FADE..FRESH - FADE + HOP]))
    }

    /// Voices of the window, in the right order. Silence is left as heard,
    /// on the first one.
    fn next_voices(&mut self) -> Result<[Vec<f32>; 2], ModelError> {
        let fresh = &self.heard[FRESH - FADE..];
        if fresh.iter().all(|s| s.abs() < SILENCE_PEAK) {
            return Ok([self.heard.clone(), vec![0.0; WINDOW]]);
        }
        let mut voices = self.model.separate(&self.heard)?;
        level::match_heard(&mut voices, &self.heard);
        if self.are_swapped(&voices) {
            voices.swap(0, 1);
        }
        Ok(voices)
    }

    /// Whether exchanging `voices` continues better what was given out; when
    /// that was silence, the louder voice goes first, so that one person
    /// alone is always the first voice.
    fn are_swapped(&self, voices: &[Vec<f32>; 2]) -> bool {
        let past = self.given.each_ref().map(|given| &given[..FRESH]);
        if past.iter().all(|past| power(past) < QUIET_POWER) {
            return power(&voices[1]) > power(&voices[0]);
        }
        let gap = |past: &[f32], voice: &[f32]| -> f64 {
            let pairs = past.iter().zip(voice);
            pairs.map(|(a, b)| f64::from(a - b).powi(2)).sum()
        };
        let kept = gap(past[0], &voices[0]) + gap(past[1], &voices[1]);
        let exchanged = gap(past[0], &voices[1]) + gap(past[1], &voices[0]);
        exchanged < kept
    }
}

/// Mean square.
fn power(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s).powi(2)).sum();
    sum / samples.len() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOW_HZ: f32 = 200.0;
    const HIGH_HZ: f32 = 1_000.0;

    fn tone(hz: f32, amplitude: f32, n: usize) -> f32 {
        let t = (n % 16_000) as f32 / 16_000.0;
        amplitude * (std::f32::consts::TAU * hz * t).sin()
    }

    /// Tells the two tones apart, at a wrong level and in an order changing
    /// every time.
    #[derive(Default)]
    struct Tones {
        runs: usize,
        fails: bool,
    }

    impl TwoVoices for Tones {
        fn separate(&mut self, heard: &[f32]) -> Result<[Vec<f32>; 2], ModelError> {
            if self.fails {
                return Err(ModelError);
            }
            self.runs += 1;
            // Averaged over one period of the high tone, the low one is left.
            let low: Vec<f32> = (0..heard.len())
                .map(|n| {
                    let around = &heard[n.saturating_sub(8)..(n + 8).min(heard.len())];
                    around.iter().sum::<f32>() / around.len() as f32
                })
                .collect();
            let high = heard.iter().zip(&low).map(|(h, l)| (h - l) * 3.0).collect();
            let mut voices = [low, high];
            if self.runs.is_multiple_of(2) {
                voices.swap(0, 1);
            }
            Ok(voices)
        }
    }

    fn run(
        stitcher: &mut Stitcher<Tones>,
        sound: impl Fn(usize) -> f32,
        hops: usize,
    ) -> [Vec<f32>; 2] {
        let mut out = [Vec::new(), Vec::new()];
        for hop in 0..hops {
            let fresh: Vec<f32> = (hop * HOP..(hop + 1) * HOP).map(&sound).collect();
            let voices = stitcher.step(&fresh).unwrap();
            for (out, voice) in out.iter_mut().zip(voices) {
                out.extend_from_slice(voice);
            }
        }
        out
    }

    #[test]
    fn each_voice_stays_on_its_track_without_any_click() {
        let mut stitcher = Stitcher::new(Tones::default());
        let sound = |n| tone(LOW_HZ, 0.3, n) + tone(HIGH_HZ, 0.1, n);
        let [low, high] = run(&mut stitcher, sound, 20);
        // Once the window is full.
        for n in WINDOW..20 * HOP {
            let heard = n - AHEAD - FADE;
            let gap = (low[n] - tone(LOW_HZ, 0.3, heard)).abs();
            assert!(gap < 0.04, "low, {n}: {gap}");
            let gap = (high[n] - tone(HIGH_HZ, 0.1, heard)).abs();
            assert!(gap < 0.04, "high, {n}: {gap}");
        }
    }

    #[test]
    fn someone_alone_after_a_silence_is_the_first_voice() {
        for already in 0..2 {
            let mut stitcher = Stitcher::new(Tones {
                runs: already,
                ..Tones::default()
            });
            let [first, second] = run(&mut stitcher, |n| tone(HIGH_HZ, 0.2, n), 8);
            assert!(power(&first) > 100.0 * power(&second));
        }
    }

    #[test]
    fn silence_costs_nothing_and_comes_out_as_heard() {
        let mut stitcher = Stitcher::new(Tones::default());
        let [first, second] = run(&mut stitcher, |_| 5e-4, 10);
        assert_eq!(stitcher.model.runs, 0);
        assert!(first[WINDOW..].iter().all(|s| *s == 5e-4));
        assert!(second.iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_failing_model_is_told() {
        let mut stitcher = Stitcher::new(Tones {
            fails: true,
            ..Tones::default()
        });
        assert!(stitcher.step(&[0.1; HOP]).is_err());
    }
}
