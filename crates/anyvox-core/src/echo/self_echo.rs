//! Detects our own audio coming back: the other side's loudspeakers play
//! what we sent, their microphone hears it, and the call brings it back
//! 0.2 to 2 s later, quieter. Translated again, it would loop between the
//! two sessions.
//!
//! Two stages, compared on the level and brightness of each 10 ms block
//! (see [`BlockFeatures`], [`EchoEnvelope`] and [`fit_at`]):
//!
//! 1. **Finding the delay.** On each audible block, the last
//!    [`ACQUIRE_BLOCKS`] heard are fitted to what the other direction
//!    played at every delay up to [`MAX_DELAY_BLOCKS`], by half blocks
//!    ([`played_at`](super::fit::played_at)), leaving out blocks
//!    silent on both sides. A delay counts only with at least
//!    [`MIN_AUDIBLE_BLOCKS`] heard, nearly all the level variation explained
//!    ([`ACQUIRE_RESIDUAL`]), a return no louder than the original
//!    ([`MAX_ECHO_GAIN`]) and, where known, a brightness shifted by a
//!    nearly constant tilt ([`MAX_TILT_SPREAD`]). It is locked once found
//!    best on several blocks in a row ([`DelayLock`]), with the gain and
//!    tilt of the return. Nothing is removed while looking: the first
//!    return of a call goes through.
//! 2. **Removing the echo.** With a delay locked, a block is echo when
//!    every block of the last [`JUDGE_BLOCKS`] where either side sounds
//!    follows what was played at that delay (give or take a block): level within [`JUDGE_TOLERANCE_DB`], brightness
//!    within [`JUDGE_TILT_GAP`] of the tilt ([`tracks`]). Pauses included,
//!    so the start of each return is caught, while another voice soon
//!    departs from it.
//!
//! The caller replaces a block judged to be echo with silence. When in
//! doubt the block goes through: a voice wrongly silenced is worse than an
//! echo let through (speaker mode has its own gate, [`MicGate`]). A steady
//! level (noise, hum) has nothing to compare and never locks a delay;
//! speech over our audio (double talk) does not follow it and goes
//! through, echo included.
//!
//! Fixed arrays only: no allocation per block.
//!
//! [`MicGate`]: super::mic_gate::MicGate

use crate::echo::delay_lock::{DELAY_TOLERANCE, DelayLock};
use crate::echo::envelope::{ENVELOPE_BLOCKS, EchoEnvelope};
use crate::echo::features::BlockFeatures;
use crate::echo::fit::{Fit, Tracking, fit_at, tracks};

/// Blocks heard compared to find the delay (500 ms).
pub const ACQUIRE_BLOCKS: usize = 50;

/// Audible blocks heard needed in the window to look for the delay.
pub const MIN_AUDIBLE_BLOCKS: usize = 20;

/// Blocks heard compared at the locked delay (200 ms).
pub const JUDGE_BLOCKS: usize = 20;

/// Longest delay looked for, in blocks (2.3 s: 2 s and a margin).
pub const MAX_DELAY_BLOCKS: usize = 230;

/// Share of the heard level variation left unexplained below which a
/// delay is a candidate for the echo path.
pub const ACQUIRE_RESIDUAL: f32 = 0.05;

/// Largest spread of the log brightness ratio for a candidate delay.
pub const MAX_TILT_SPREAD: f32 = 0.1;

/// Largest gap, in dB, between a level heard and the level expected from
/// the echo path.
pub const JUDGE_TOLERANCE_DB: f32 = 6.0;

/// Largest gap of the log brightness ratio from the tilt of the path.
pub const JUDGE_TILT_GAP: f32 = 0.2;

/// Loudest return accepted, per unit of level played: an echo is not
/// louder than the original (a margin for level measurement).
pub const MAX_ECHO_GAIN: f32 = 1.25;

const _: () = assert!(MAX_DELAY_BLOCKS + 2 + ACQUIRE_BLOCKS <= ENVELOPE_BLOCKS);
const _: () = assert!(JUDGE_BLOCKS <= ACQUIRE_BLOCKS);

/// Gain and tilt of the return on the locked path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Path {
    gain: f32,
    tilt: Option<f32>,
}

/// Compares what one direction hears with what the other played.
#[derive(Clone, Debug)]
pub struct SelfEchoGuard {
    heard: [BlockFeatures; ACQUIRE_BLOCKS],
    next: usize,
    audible_floor: f32,
    lock: DelayLock,
    path: Path,
}

impl SelfEchoGuard {
    /// A guard ignoring blocks below `audible_floor` (linear RMS).
    pub fn new(audible_floor: f32) -> Self {
        Self {
            heard: [BlockFeatures::default(); ACQUIRE_BLOCKS],
            next: 0,
            audible_floor,
            lock: DelayLock::default(),
            path: Path::default(),
        }
    }

    /// Records the block heard now and tells whether it is our own audio
    /// coming back, judged against `played`.
    pub fn is_echo(&mut self, heard: BlockFeatures, played: &EchoEnvelope) -> bool {
        let heard = BlockFeatures {
            level: BlockFeatures::level_only(heard.level).level,
            brightness: if heard.brightness.is_finite() {
                heard.brightness.max(0.0)
            } else {
                0.0
            },
        };
        self.heard[self.next] = heard;
        self.next = (self.next + 1) % ACQUIRE_BLOCKS;
        if heard.level < self.audible_floor {
            return false;
        }
        if !played.audible_within(MAX_DELAY_BLOCKS + ACQUIRE_BLOCKS) {
            return false;
        }
        let window = self.window();
        // Still following the path found: no need to look again.
        if let Some(half_blocks) = self.lock.delay()
            && self.follows_path(&window, played, half_blocks)
        {
            return true;
        }
        let best = self.best_delay(&window, played);
        self.lock.observe(best.map(|(half_blocks, _)| half_blocks));
        let Some(half_blocks) = self.lock.delay() else {
            return false;
        };
        if let Some((found, fit)) = best
            && found.abs_diff(half_blocks) <= DELAY_TOLERANCE
        {
            self.path = Path {
                gain: fit.gain,
                tilt: fit.tilt.map(|(tilt, _)| tilt),
            };
        }
        self.follows_path(&window, played, half_blocks)
    }

    /// Whether the last [`JUDGE_BLOCKS`] of `window` follow the path at
    /// `half_blocks`.
    fn follows_path(
        &self,
        window: &[BlockFeatures],
        played: &EchoEnvelope,
        half_blocks: usize,
    ) -> bool {
        let tracking = Tracking {
            gain: self.path.gain,
            tilt: self.path.tilt,
            floor: self.audible_floor,
            level_db: JUDGE_TOLERANCE_DB,
            tilt_gap: JUDGE_TILT_GAP,
        };
        tracks(
            &window[..JUDGE_BLOCKS],
            played,
            half_blocks / 2,
            1,
            tracking,
        )
    }

    /// The delay of the echo path, once found, in half blocks (5 ms).
    pub fn locked_delay(&self) -> Option<usize> {
        self.lock.delay()
    }

    /// Forgets what was heard and the path found.
    pub fn reset(&mut self) {
        self.heard = [BlockFeatures::default(); ACQUIRE_BLOCKS];
        self.next = 0;
        self.lock.reset();
        self.path = Path::default();
    }

    /// Blocks heard, newest first.
    fn window(&self) -> [BlockFeatures; ACQUIRE_BLOCKS] {
        std::array::from_fn(|age| {
            self.heard[(self.next + ACQUIRE_BLOCKS - 1 - age) % ACQUIRE_BLOCKS]
        })
    }

    /// The delay, in half blocks, best explaining `window` (newest first)
    /// and its fit, if one explains it well enough.
    fn best_delay(&self, window: &[BlockFeatures], played: &EchoEnvelope) -> Option<(usize, Fit)> {
        (0..=2 * MAX_DELAY_BLOCKS)
            .filter_map(|delay| {
                fit_at(window, played, delay, self.audible_floor).map(|fit| (delay, fit))
            })
            .filter(|(_, fit)| {
                fit.audible >= MIN_AUDIBLE_BLOCKS
                    && fit.residual <= ACQUIRE_RESIDUAL
                    && fit.gain <= MAX_ECHO_GAIN
                    && fit.tilt.is_none_or(|(_, spread)| spread <= MAX_TILT_SPREAD)
            })
            .min_by(|a, b| a.1.residual.total_cmp(&b.1.residual))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::echo::delay_lock::CONFIRM_BLOCKS;

    const FLOOR: f32 = 0.003;

    /// A speech-like envelope: syllables of varying loudness and length.
    fn speech(i: usize) -> f32 {
        let syllable = (i / 7) % 5;
        [0.30, 0.12, 0.25, 0.05, 0.20][syllable] * (1.0 + 0.3 * ((i * 7919) % 13) as f32 / 13.0)
    }

    /// Plays two utterances and returns, per utterance, how many audible
    /// blocks of the return were let through.
    fn returns_let_through(delay: usize, gain: f32) -> [usize; 2] {
        let mut played = EchoEnvelope::new(FLOOR);
        let mut guard = SelfEchoGuard::new(FLOOR);
        let mut passed = [0; 2];
        for i in 0..1_000 {
            let out = if i < 300 || (500..800).contains(&i) {
                speech(i)
            } else {
                0.0
            };
            played.push(out);
            let back = if i >= delay && (i - delay < 300 || (500..800).contains(&(i - delay))) {
                gain * speech(i - delay)
            } else {
                0.0
            };
            if !guard.is_echo(BlockFeatures::level_only(back), &played) && back >= FLOOR {
                passed[usize::from(i - delay >= 500)] += 1;
            }
        }
        passed
    }

    #[test]
    fn the_delay_is_found_then_returns_are_removed_from_their_start() {
        for delay in [20, 50, 100, 150, 200] {
            let [first, second] = returns_let_through(delay, 0.4);
            assert!(
                first <= ACQUIRE_BLOCKS + CONFIRM_BLOCKS as usize,
                "delay {delay}: {first} blocks before the lock"
            );
            assert_eq!(second, 0, "delay {delay}");
        }
    }

    #[test]
    fn a_return_louder_than_the_original_is_not_echo() {
        let [first, second] = returns_let_through(50, 2.0);
        assert_eq!(first + second, 2 * 300);
    }

    #[test]
    fn a_steady_level_is_never_echo() {
        let mut played = EchoEnvelope::new(FLOOR);
        let mut guard = SelfEchoGuard::new(FLOOR);
        for i in 0..600 {
            played.push(speech(i));
            assert!(
                !guard.is_echo(BlockFeatures::level_only(0.05), &played),
                "block {i}"
            );
        }
    }

    #[test]
    fn nothing_played_means_no_echo() {
        let played = EchoEnvelope::new(FLOOR);
        let mut guard = SelfEchoGuard::new(FLOOR);
        assert!(!guard.is_echo(BlockFeatures::level_only(0.3), &played));
    }
}
