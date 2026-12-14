//! Peaks of the audio actually handed to the session, for the sound traces.
//!
//! Each sent chunk carries where its audio was captured (its uplink
//! position); its peaks are kept per 10 ms uplink block, by block ordinal,
//! until the caller takes them, so audio held while a session opened is
//! traced at the time it was heard, not at the time it went out. Padding is
//! not audio and is never recorded. Storage is inline: nothing allocates.

use std::fmt;

use super::uplink::BLOCK_UPLINK_SAMPLES;

/// Blocks kept between two takes: more than one burst of held audio sends
/// (the pre-roll and a chunk, about 90 blocks).
const CAPACITY: usize = 256;

/// Full scale of a PCM16 sample.
const FULL_SCALE: f32 = 32_768.0;

/// Peaks of sent audio by uplink block ordinal, oldest first.
#[derive(Clone)]
pub struct SentLevels {
    entries: [(u64, f32); CAPACITY],
    len: usize,
}

impl SentLevels {
    /// Nothing recorded.
    pub const fn new() -> Self {
        Self {
            entries: [(0, 0.0); CAPACITY],
            len: 0,
        }
    }

    /// Records `samples` sent, captured from uplink position `start`
    /// (samples analysed before them). Beyond [`CAPACITY`] blocks between
    /// two takes, the newest are not recorded.
    pub fn record(&mut self, start: u64, samples: &[i16]) {
        let block = BLOCK_UPLINK_SAMPLES as u64;
        let mut at = start;
        let mut rest = samples;
        while !rest.is_empty() {
            let ordinal = at / block;
            let room = usize::try_from(block - at % block).unwrap_or(usize::MAX);
            let (piece, tail) = rest.split_at(room.min(rest.len()));
            let peak = piece
                .iter()
                .map(|s| f32::from(s.unsigned_abs()) / FULL_SCALE)
                .fold(0.0_f32, f32::max);
            self.add(ordinal, peak);
            at = at.saturating_add(piece.len() as u64);
            rest = tail;
        }
    }

    fn add(&mut self, ordinal: u64, peak: f32) {
        if let Some((last, level)) = self.entries[..self.len].last_mut()
            && *last == ordinal
        {
            *level = level.max(peak);
            return;
        }
        if self.len < CAPACITY {
            self.entries[self.len] = (ordinal, peak);
            self.len += 1;
        }
    }

    /// Hands every block recorded since the last take to `f` (ordinal,
    /// linear peak), oldest first, then forgets them.
    pub fn take(&mut self, mut f: impl FnMut(u64, f32)) {
        for (ordinal, peak) in &self.entries[..self.len] {
            f(*ordinal, *peak);
        }
        self.len = 0;
    }

    /// Whether nothing waits to be taken.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for SentLevels {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for SentLevels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SentLevels")
            .field("pending", &self.len)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(levels: &mut SentLevels) -> Vec<(u64, f32)> {
        let mut all = Vec::new();
        levels.take(|ordinal, peak| all.push((ordinal, peak)));
        all
    }

    #[test]
    fn peaks_are_kept_per_block() {
        let mut levels = SentLevels::new();
        let mut samples = [0_i16; 2 * BLOCK_UPLINK_SAMPLES];
        samples[3] = 16_384;
        samples[BLOCK_UPLINK_SAMPLES + 7] = -8_192;
        levels.record(5 * BLOCK_UPLINK_SAMPLES as u64, &samples);
        assert_eq!(taken(&mut levels), [(5, 0.5), (6, 0.25)]);
        assert!(levels.is_empty());
        assert!(taken(&mut levels).is_empty());
    }

    #[test]
    fn a_span_across_blocks_is_split_where_they_meet() {
        let mut levels = SentLevels::new();
        let half = BLOCK_UPLINK_SAMPLES / 2;
        levels.record(half as u64, &[16_384; BLOCK_UPLINK_SAMPLES]);
        // Then the rest of block 1, merged with what it had.
        levels.record((BLOCK_UPLINK_SAMPLES + half) as u64, &[32_767; 10]);
        let all = taken(&mut levels);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0], (0, 0.5));
        assert_eq!(all[1].0, 1);
        assert!(all[1].1 > 0.99);
    }
}
