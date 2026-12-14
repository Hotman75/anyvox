//! Pre-roll buffer keeping the 800 ms before speech onset.
//!
//! While nobody speaks, the uplink keeps the most recent audio here (PCM16
//! mono at 16 kHz, after resampling); when speech starts, it is sent first,
//! so the attack of the first word is never cut. The oldest samples are
//! overwritten. Storage is allocated once, at construction.

use std::fmt;
use std::time::Duration;

use crate::audio::format::{UPLINK_SAMPLE_RATE, samples_in};

/// Default pre-roll length (500 ms until 14/12/2026: the detector may
/// confirm a soft first word late, and its attack was lost).
pub const DEFAULT_PRE_ROLL: Duration = Duration::from_millis(800);

/// Ring of the most recent uplink samples.
pub struct PreRoll {
    samples: Box<[i16]>,
    start: usize,
    len: usize,
}

impl PreRoll {
    /// A pre-roll holding the last `duration` of uplink audio.
    pub fn new(duration: Duration) -> Self {
        let capacity = samples_in(UPLINK_SAMPLE_RATE, duration).max(1);
        Self {
            samples: vec![0; capacity].into_boxed_slice(),
            start: 0,
            len: 0,
        }
    }

    /// Appends `samples`, overwriting the oldest once full.
    pub fn push(&mut self, samples: &[i16]) {
        let capacity = self.samples.len();
        for sample in samples {
            let end = (self.start + self.len) % capacity;
            self.samples[end] = *sample;
            if self.len == capacity {
                self.start = (self.start + 1) % capacity;
            } else {
                self.len += 1;
            }
        }
    }

    /// Hands the kept samples to `sink`, oldest first (in at most two
    /// slices), then empties the pre-roll.
    pub fn drain(&mut self, mut sink: impl FnMut(&[i16])) {
        let capacity = self.samples.len();
        let first = self.len.min(capacity - self.start);
        if first > 0 {
            sink(&self.samples[self.start..self.start + first]);
        }
        let second = self.len - first;
        if second > 0 {
            sink(&self.samples[..second]);
        }
        self.clear();
    }

    /// Drops the kept samples.
    pub fn clear(&mut self) {
        self.start = 0;
        self.len = 0;
    }

    /// Samples kept.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing is kept.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Most samples kept.
    pub fn capacity(&self) -> usize {
        self.samples.len()
    }
}

impl Default for PreRoll {
    fn default() -> Self {
        Self::new(DEFAULT_PRE_ROLL)
    }
}

impl fmt::Debug for PreRoll {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreRoll")
            .field("capacity", &self.samples.len())
            .field("len", &self.len)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drained(pre_roll: &mut PreRoll) -> Vec<i16> {
        let mut out = Vec::new();
        pre_roll.drain(|s| out.extend_from_slice(s));
        out
    }

    #[test]
    fn default_keeps_800_ms() {
        assert_eq!(PreRoll::default().capacity(), 12_800);
    }

    #[test]
    fn keeps_most_recent_in_order() {
        let mut pre_roll = PreRoll::new(Duration::from_micros(250)); // 4 samples
        assert_eq!(pre_roll.capacity(), 4);
        pre_roll.push(&[1, 2, 3]);
        pre_roll.push(&[4, 5, 6]);
        assert_eq!(drained(&mut pre_roll), [3, 4, 5, 6]);
        assert!(pre_roll.is_empty());
        pre_roll.push(&[7]);
        assert_eq!(drained(&mut pre_roll), [7]);
    }
}
