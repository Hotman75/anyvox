//! Silence of a captured application, judged on the samples: the process
//! loopback keeps delivering zeros every 10 ms whether the application is
//! quiet, muted, gone or never existed, and never flags them (J0-8).

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;

/// Level under which a sample counts as silence: −80 dBFS.
const SILENCE_LEVEL: f32 = 1e-4;

/// Silence lasting this long makes the application silent: 500 ms.
const SILENCE_HOLD_SAMPLES: usize = INTERNAL_SAMPLE_RATE as usize / 2;

/// Follows how long the captured audio has stayed silent.
#[derive(Debug, Clone)]
pub(crate) struct SilenceTracker {
    level: f32,
    hold: usize,
    quiet_run: usize,
}

impl SilenceTracker {
    /// The tracker used by the capture; silent until a sound comes.
    pub(crate) fn new() -> Self {
        Self::with(SILENCE_LEVEL, SILENCE_HOLD_SAMPLES)
    }

    fn with(level: f32, hold: usize) -> Self {
        Self {
            level,
            hold,
            quiet_run: hold,
        }
    }

    /// Takes the next block of mono samples into account.
    pub(crate) fn update(&mut self, block: &[f32]) {
        match block.iter().rposition(|sample| sample.abs() > self.level) {
            Some(last_loud) => self.quiet_run = block.len() - 1 - last_loud,
            None => self.quiet_run = self.quiet_run.saturating_add(block.len()),
        }
    }

    /// Whether the audio has been silent for the whole hold time.
    pub(crate) fn is_silent(&self) -> bool {
        self.quiet_run >= self.hold
    }

    /// Back to silent, as after a new attachment.
    pub(crate) fn reset(&mut self) {
        self.quiet_run = self.hold;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_until_a_sound_then_after_the_hold() {
        let mut tracker = SilenceTracker::with(0.01, 100);
        assert!(tracker.is_silent());
        tracker.update(&[0.0; 50]);
        assert!(tracker.is_silent());

        let mut block = [0.0_f32; 50];
        block[10] = 0.5;
        tracker.update(&block);
        assert!(!tracker.is_silent());

        // 39 quiet samples after the sound, then 60 more: 99 < 100.
        tracker.update(&[0.001; 60]);
        assert!(!tracker.is_silent());
        tracker.update(&[0.0; 1]);
        assert!(tracker.is_silent());
    }

    #[test]
    fn negative_peaks_count_as_sound() {
        let mut tracker = SilenceTracker::with(0.01, 10);
        tracker.update(&[-0.5]);
        assert!(!tracker.is_silent());
    }

    #[test]
    fn reset_makes_it_silent_again() {
        let mut tracker = SilenceTracker::with(0.01, 10);
        tracker.update(&[1.0]);
        tracker.reset();
        assert!(tracker.is_silent());
    }
}
