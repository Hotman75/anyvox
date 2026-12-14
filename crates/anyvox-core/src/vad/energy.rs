//! Energy-based voice activity detector with an adaptive noise floor.
//!
//! Per 10 ms block:
//!
//! 1. the level is the block's RMS in dBFS;
//! 2. the noise floor is the lowest level over the last 1.5 s (minimum
//!    statistics): steady noise becomes the floor within 1.5 s, while the
//!    pauses of normal speech keep the floor low;
//! 3. a block is voiced when its level is at least 10 dB above the floor and
//!    above an absolute gate of −50 dBFS;
//! 4. speech starts after 2 voiced blocks in a row (20 ms, ignores clicks)
//!    and ends 600 ms after the last voiced block (bridges syllable gaps
//!    and the short breaths between phrases, so a brief pause never ends
//!    the speech and its stream).
//!
//! Blocks of missing audio ([`VoiceDetector::detect_missing`]) count as
//! unvoiced but leave the floor alone.
//!
//! The floor history is stored inline: nothing allocates.

use std::time::Duration;

use super::VoiceDetector;
use crate::audio::block::AudioBlock;
use crate::audio::format::BLOCK_DURATION;
use crate::audio::level::{Level, to_dbfs};

/// Most blocks of level history the floor can look back on.
const MAX_FLOOR_BLOCKS: usize = 300;

/// Lowest floor considered, in dBFS (digital silence would give −120).
const FLOOR_MIN_DBFS: f32 = -90.0;

/// Thresholds of the energy detector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnergyVadConfig {
    /// Level above the noise floor that counts as voiced, in decibels.
    pub margin_db: f32,
    /// Level below which nothing counts as voiced, in dBFS.
    pub gate_dbfs: f32,
    /// Window over which the noise floor is the lowest level (3 s at most).
    pub floor_window: Duration,
    /// Voiced blocks in a row needed to start speech.
    pub attack_blocks: u32,
    /// Speech ends this long after the last voiced block.
    pub release: Duration,
}

impl Default for EnergyVadConfig {
    fn default() -> Self {
        Self {
            margin_db: 10.0,
            gate_dbfs: -50.0,
            floor_window: Duration::from_millis(1_500),
            attack_blocks: 2,
            // 600 ms (200 ms until 14/12/2026): a short pause between
            // phrases no longer ends the speech; +400 ms of tail at most.
            release: Duration::from_millis(600),
        }
    }
}

/// [`VoiceDetector`] comparing each block's energy with a noise floor.
#[derive(Clone, Debug)]
pub struct EnergyVad {
    config: EnergyVadConfig,
    history: [f32; MAX_FLOOR_BLOCKS],
    window: usize,
    filled: usize,
    next: usize,
    voiced_run: u32,
    release_blocks: u32,
    release_left: u32,
    active: bool,
}

impl EnergyVad {
    /// A detector with the given thresholds.
    pub fn new(config: EnergyVadConfig) -> Self {
        let blocks = |d: Duration| {
            usize::try_from(d.as_nanos() / BLOCK_DURATION.as_nanos()).unwrap_or(usize::MAX)
        };
        Self {
            config,
            history: [FLOOR_MIN_DBFS; MAX_FLOOR_BLOCKS],
            window: blocks(config.floor_window).clamp(1, MAX_FLOOR_BLOCKS),
            filled: 0,
            next: 0,
            voiced_run: 0,
            release_blocks: u32::try_from(blocks(config.release)).unwrap_or(u32::MAX),
            release_left: 0,
            active: false,
        }
    }

    /// Current noise floor in dBFS; `None` before the first block.
    pub fn noise_floor(&self) -> Option<f32> {
        self.history[..self.filled].iter().copied().reduce(f32::min)
    }

    fn record(&mut self, level: f32) {
        self.history[self.next] = level;
        self.next = (self.next + 1) % self.window;
        self.filled = (self.filled + 1).min(self.window);
    }

    /// Moves the attack and release counters on a block judged `voiced`;
    /// returns whether speech is in progress.
    fn update(&mut self, voiced: bool) -> bool {
        if voiced {
            self.voiced_run = self.voiced_run.saturating_add(1);
            if self.voiced_run >= self.config.attack_blocks.max(1) {
                self.active = true;
            }
            if self.active {
                self.release_left = self.release_blocks;
            }
        } else {
            self.voiced_run = 0;
            if self.active {
                if self.release_left == 0 {
                    self.active = false;
                } else {
                    self.release_left -= 1;
                }
            }
        }
        self.active
    }
}

impl Default for EnergyVad {
    fn default() -> Self {
        Self::new(EnergyVadConfig::default())
    }
}

impl VoiceDetector for EnergyVad {
    fn detect(&mut self, block: &AudioBlock) -> bool {
        let level = to_dbfs(Level::measure(block.samples()).rms).max(FLOOR_MIN_DBFS);
        self.record(level);
        let floor = self.noise_floor().unwrap_or(level);
        let voiced = level >= self.config.gate_dbfs && level >= floor + self.config.margin_db;
        self.update(voiced)
    }

    /// An unvoiced block that leaves the noise floor as it is.
    fn detect_missing(&mut self) -> bool {
        self.update(false)
    }

    fn reset(&mut self) {
        *self = Self::new(self.config);
    }

    /// Speech is confirmed on the last block of the attack run: it began
    /// at the first one.
    fn onset_delay(&self) -> Duration {
        BLOCK_DURATION * self.config.attack_blocks.max(1).saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(amplitude: f32) -> AudioBlock {
        AudioBlock::from_array(std::array::from_fn(|i| {
            if i % 2 == 0 { amplitude } else { -amplitude }
        }))
    }

    #[test]
    fn silence_is_never_speech() {
        let mut vad = EnergyVad::default();
        assert!((0..500).all(|_| !vad.detect(&AudioBlock::silence())));
    }

    #[test]
    fn steady_noise_is_never_speech() {
        let mut vad = EnergyVad::default();
        assert!((0..500).all(|_| !vad.detect(&block(0.02))));
    }

    #[test]
    fn loud_onset_after_silence_needs_two_blocks_then_releases() {
        let mut vad = EnergyVad::default();
        for _ in 0..50 {
            vad.detect(&AudioBlock::silence());
        }
        assert!(!vad.detect(&block(0.1)));
        assert!(vad.detect(&block(0.1)));
        // 600 ms release: 60 quiet blocks still count as speech.
        assert!((0..60).all(|_| vad.detect(&AudioBlock::silence())));
        assert!(!vad.detect(&AudioBlock::silence()));
    }

    #[test]
    fn noise_appearing_after_silence_is_absorbed_by_the_floor() {
        let mut vad = EnergyVad::default();
        for _ in 0..200 {
            vad.detect(&AudioBlock::silence());
        }
        let decisions: Vec<bool> = (0..500).map(|_| vad.detect(&block(0.02))).collect();
        assert!(decisions[300..].iter().all(|d| !d));
    }

    /// Missing audio ends speech after the release, but the floor learnt
    /// on steady noise stays: the noise coming back is not speech.
    #[test]
    fn missing_audio_ends_speech_without_lowering_the_floor() {
        let mut vad = EnergyVad::default();
        for _ in 0..200 {
            vad.detect(&block(0.01));
        }
        let floor = vad.noise_floor();
        assert!(!vad.detect(&block(0.3)), "attack");
        assert!((0..10).all(|_| vad.detect(&block(0.3))));
        assert!((0..60).all(|_| vad.detect_missing()));
        assert!(!vad.detect_missing(), "speech ended");
        assert_eq!(vad.noise_floor(), floor);
        assert!((0..300).all(|_| !vad.detect(&block(0.01))));
    }

    /// A 500 ms pause between two phrases is not the end of speech.
    #[test]
    fn a_half_second_pause_does_not_end_speech() {
        let mut vad = EnergyVad::default();
        for _ in 0..50 {
            vad.detect(&AudioBlock::silence());
        }
        assert!(!vad.detect(&block(0.1)), "attack");
        assert!((0..30).all(|_| vad.detect(&block(0.1))));
        assert!(
            (0..50).all(|_| vad.detect(&AudioBlock::silence())),
            "500 ms pause"
        );
        assert!(
            vad.detect(&block(0.1)),
            "speech resumes without a new onset"
        );
    }

    #[test]
    fn reset_forgets_the_floor() {
        let mut vad = EnergyVad::default();
        vad.detect(&block(0.3));
        vad.reset();
        assert_eq!(vad.noise_floor(), None);
    }
}
