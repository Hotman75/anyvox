//! Clock drift correction between two hardware clocks (pass-through path).
//!
//! The microphone and the virtual cable run on different clocks: over time
//! the playback queue slowly fills up or runs dry (0.1 % is about 0.6 s in
//! 10 minutes). The [`DriftCompensator`] watches the queue's fill level,
//! smoothed over about half a second, and keeps it near a target by
//! removing or repeating one sample in a 10 ms block:
//!
//! - inside the dead band around the target, blocks pass through unchanged
//!   (bit-exact);
//! - outside it, a correction is made only in a quiet block (peak below
//!   [`DriftConfig::quiet_peak`]), where it cannot be heard;
//! - beyond the hard limit, a correction is made whatever the content.
//!
//! A correction re-reads the block by linear interpolation over 479 or 481
//! points; the first and last samples are kept, so block boundaries stay
//! continuous and the pitch moves by 0.2 % for 10 ms. One correction per
//! block at most corrects up to 0.2 % of drift. Nothing allocates.

use std::time::Duration;

use super::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE, samples_in};

/// Largest number of samples [`DriftCompensator::process`] writes.
pub const MAX_OUTPUT_SAMPLES: usize = BLOCK_SAMPLES + 1;

/// Weight of each new fill reading in the smoothed fill (about 0.5 s at 10 ms blocks).
const SMOOTHING: f32 = 1.0 / 50.0;

/// Thresholds of the drift compensator, in samples at 48 kHz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftConfig {
    /// Fill level to keep.
    pub target: usize,
    /// Distance from the target tolerated without any correction.
    pub dead_band: usize,
    /// Distance from the target beyond which corrections happen even
    /// while audio is playing.
    pub hard_limit: usize,
    /// Peak below which a block counts as quiet.
    pub quiet_peak: f32,
}

impl Default for DriftConfig {
    fn default() -> Self {
        let ms = |n| samples_in(INTERNAL_SAMPLE_RATE, Duration::from_millis(n));
        Self {
            target: ms(30),
            dead_band: ms(5),
            hard_limit: ms(15),
            quiet_peak: 0.01,
        }
    }
}

/// What a call to [`DriftCompensator::process`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DriftAction {
    /// The block was copied unchanged.
    Kept,
    /// One sample was removed (the queue was too full).
    Dropped,
    /// One sample was added (the queue was running dry).
    Inserted,
}

/// Keeps a playback queue near its target fill level, one block at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftCompensator {
    config: DriftConfig,
    smoothed_fill: Option<f32>,
    dropped: u64,
    inserted: u64,
}

impl DriftCompensator {
    /// A compensator with the given thresholds.
    pub fn new(config: DriftConfig) -> Self {
        Self {
            config,
            smoothed_fill: None,
            dropped: 0,
            inserted: 0,
        }
    }

    /// Thresholds in use.
    pub fn config(&self) -> DriftConfig {
        self.config
    }

    /// Writes `input`, possibly one sample shorter or longer, into `output`;
    /// returns how many samples were written (479, 480 or 481) and what was
    /// done. `queued` is the number of samples waiting in the playback queue
    /// before this block is written.
    pub fn process(
        &mut self,
        input: &[f32; BLOCK_SAMPLES],
        queued: usize,
        output: &mut [f32; MAX_OUTPUT_SAMPLES],
    ) -> (usize, DriftAction) {
        let action = self.decide(input, queued);
        let len = match action {
            DriftAction::Kept => {
                output[..BLOCK_SAMPLES].copy_from_slice(input);
                return (BLOCK_SAMPLES, action);
            }
            DriftAction::Dropped => {
                self.dropped += 1;
                BLOCK_SAMPLES - 1
            }
            DriftAction::Inserted => {
                self.inserted += 1;
                BLOCK_SAMPLES + 1
            }
        };
        stretch(input, &mut output[..len]);
        // The written block changes the queue by one sample at once.
        if let Some(fill) = self.smoothed_fill.as_mut() {
            *fill += len as f32 - BLOCK_SAMPLES as f32;
        }
        (len, action)
    }

    fn decide(&mut self, input: &[f32; BLOCK_SAMPLES], queued: usize) -> DriftAction {
        let reading = queued as f32;
        let fill = match self.smoothed_fill {
            Some(previous) => previous + (reading - previous) * SMOOTHING,
            None => reading,
        };
        self.smoothed_fill = Some(fill);

        let error = fill - self.config.target as f32;
        let distance = error.abs();
        if distance <= self.config.dead_band as f32 {
            return DriftAction::Kept;
        }
        let quiet = input.iter().all(|s| s.abs() < self.config.quiet_peak);
        if !quiet && distance <= self.config.hard_limit as f32 {
            return DriftAction::Kept;
        }
        if error > 0.0 {
            DriftAction::Dropped
        } else {
            DriftAction::Inserted
        }
    }

    /// Samples removed so far.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Samples added so far.
    pub fn inserted(&self) -> u64 {
        self.inserted
    }

    /// Forgets the smoothed fill level (after the queue was purged or reopened).
    pub fn reset(&mut self) {
        self.smoothed_fill = None;
    }
}

/// Resamples `input` onto `output.len()` points spanning the same first and
/// last samples, by linear interpolation.
fn stretch(input: &[f32], output: &mut [f32]) {
    let last_in = input.len() - 1;
    let last_out = output.len() - 1;
    for (i, out) in output.iter_mut().enumerate() {
        // Integer arithmetic keeps the endpoints exact.
        let numerator = i * last_in;
        let index = numerator / last_out;
        let frac = (numerator % last_out) as f32 / last_out as f32;
        let a = input[index];
        let b = input[(index + 1).min(last_in)];
        *out = a + (b - a) * frac;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp_block() -> [f32; BLOCK_SAMPLES] {
        std::array::from_fn(|i| i as f32 / BLOCK_SAMPLES as f32)
    }

    #[test]
    fn keeps_block_exact_near_target() {
        let config = DriftConfig::default();
        let mut drift = DriftCompensator::new(config);
        let input = ramp_block();
        let mut output = [0.0; MAX_OUTPUT_SAMPLES];
        let (len, action) = drift.process(&input, config.target, &mut output);
        assert_eq!((len, action), (BLOCK_SAMPLES, DriftAction::Kept));
        assert_eq!(&output[..len], &input[..]);
    }

    #[test]
    fn drops_in_quiet_block_when_too_full() {
        let config = DriftConfig::default();
        let mut drift = DriftCompensator::new(config);
        let input = [0.001; BLOCK_SAMPLES];
        let mut output = [0.0; MAX_OUTPUT_SAMPLES];
        let queued = config.target + config.dead_band + 10;
        let (len, action) = drift.process(&input, queued, &mut output);
        assert_eq!((len, action), (BLOCK_SAMPLES - 1, DriftAction::Dropped));
        assert_eq!(drift.dropped(), 1);
    }

    #[test]
    fn waits_for_quiet_block_unless_beyond_hard_limit() {
        let config = DriftConfig::default();
        let loud = [0.5; BLOCK_SAMPLES];
        let mut output = [0.0; MAX_OUTPUT_SAMPLES];

        let mut drift = DriftCompensator::new(config);
        let soft = config.target - config.dead_band - 10;
        assert_eq!(drift.process(&loud, soft, &mut output).1, DriftAction::Kept);

        let mut drift = DriftCompensator::new(config);
        let hard = config.target - config.hard_limit - 10;
        let (len, action) = drift.process(&loud, hard, &mut output);
        assert_eq!((len, action), (BLOCK_SAMPLES + 1, DriftAction::Inserted));
        assert!(output[..len].iter().all(|s| *s == 0.5));
    }

    #[test]
    fn stretch_keeps_endpoints_and_stays_monotonic() {
        let input = ramp_block();
        for len in [BLOCK_SAMPLES - 1, BLOCK_SAMPLES + 1] {
            let mut output = vec![0.0; len];
            stretch(&input, &mut output);
            assert_eq!(output[0], input[0]);
            assert_eq!(output[len - 1], input[BLOCK_SAMPLES - 1]);
            assert!(output.windows(2).all(|w| w[1] >= w[0]));
        }
    }
}
