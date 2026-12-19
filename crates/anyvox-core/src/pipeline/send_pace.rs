//! How fast held audio goes out: an allowance that grows with real time.

use super::uplink::BLOCK_UPLINK_SAMPLES;
use crate::audio::format::UPLINK_CHUNK_SAMPLES;

/// Chunks waiting from which a steady pace catches up (more than two lumps
/// of a quarter of a second), until none is left.
const STEADY_LATE: usize = 5;
/// Blocks (4 s) catching up may take: the longest queue, 10 s, goes out in
/// 3.3 s.
const CATCHING_UP_MAX: u32 = 400;

/// Uplink samples a block may send at `factor` times real time (at least
/// real time, at most `usize::MAX`).
fn per_block(factor: u32) -> usize {
    BLOCK_UPLINK_SAMPLES.saturating_mul(usize::try_from(factor.max(1)).unwrap_or(usize::MAX))
}

/// The sending allowance, in uplink samples.
#[derive(Debug)]
pub(super) struct SendPace {
    credit: usize,
    /// What a block adds while held audio goes out.
    burst: usize,
    /// Most allowance kept: the pre-roll's worth and a chunk.
    most: usize,
    steady: bool,
    /// Steady, but too much waits: it goes out at the burst pace.
    late: bool,
    /// Blocks it has been so.
    late_for: u32,
}

impl SendPace {
    /// A pace sending `pre_roll` samples at once, then at most `factor`
    /// times real time.
    pub fn new(pre_roll: usize, factor: u32) -> Self {
        let most = pre_roll.saturating_add(UPLINK_CHUNK_SAMPLES);
        Self {
            credit: most,
            burst: per_block(factor),
            most,
            steady: false,
            late: false,
            late_for: 0,
        }
    }

    /// At most `factor` times real time from the next block.
    pub fn set_burst_factor(&mut self, factor: u32) {
        self.burst = per_block(factor);
    }

    /// Sends one chunk at a time, at real time once what was held has gone
    /// out. For audio coming in lumps: sent as it comes, the service more
    /// often leaves out the beginning of the first sentence.
    pub fn set_steady(&mut self, steady: bool) {
        self.steady = steady;
        self.late = false;
        self.credit = self.credit.min(self.most());
    }

    /// Ten milliseconds went by, `queued` chunks waiting, `held` until a
    /// session takes them or free to go.
    pub fn block_elapsed(&mut self, queued: usize, held: bool) {
        self.late = queued > if self.late || held { 0 } else { STEADY_LATE };
        self.late_for = if self.late && !held {
            self.late_for.saturating_add(1)
        } else {
            0
        };
        let gain = if self.steady && !self.late {
            BLOCK_UPLINK_SAMPLES
        } else {
            self.burst
        };
        self.credit = self.credit.saturating_add(gain).min(self.most());
    }

    /// Whether chunks wait because of the steady pace, not of a service or a
    /// network that does not take them.
    pub fn is_catching_up(&self) -> bool {
        self.steady && self.late && self.late_for <= CATCHING_UP_MAX
    }

    /// Whether a chunk may go out now.
    pub fn allows_chunk(&self) -> bool {
        self.credit >= UPLINK_CHUNK_SAMPLES
    }

    /// A chunk went out.
    pub fn chunk_sent(&mut self) {
        self.credit = self.credit.saturating_sub(UPLINK_CHUNK_SAMPLES);
    }

    /// Back to the whole allowance.
    pub fn reset(&mut self) {
        self.late = false;
        self.credit = self.most();
    }

    fn most(&self) -> usize {
        match (self.steady, self.late) {
            (false, _) => self.most,
            (true, false) => UPLINK_CHUNK_SAMPLES,
            // What a block adds past a chunk is not lost, but never makes
            // two.
            (true, true) => UPLINK_CHUNK_SAMPLES
                .saturating_add(self.burst)
                .min(2 * UPLINK_CHUNK_SAMPLES - 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Blocks at which chunks go out, `held` waiting first, then lumps of
    /// two and three chunks, one every 25 blocks.
    fn sent_at(steady: bool, held: usize, blocks: usize) -> Vec<usize> {
        let mut pace = SendPace::new(8 * UPLINK_CHUNK_SAMPLES, 4);
        pace.set_steady(steady);
        let mut queued = held;
        let mut sent = Vec::new();
        for block in 0..blocks {
            if block % 25 == 0 {
                queued += 2 + block / 25 % 2;
            }
            pace.block_elapsed(queued, false);
            while queued > 0 && pace.allows_chunk() {
                pace.chunk_sent();
                queued -= 1;
                sent.push(block);
            }
        }
        sent
    }

    #[test]
    fn lumps_go_out_as_they_come_by_default() {
        let sent = sent_at(false, 0, 500);
        assert!(sent.iter().all(|block| block % 25 == 0));
    }

    #[test]
    fn steady_sends_a_chunk_every_hundred_milliseconds() {
        let sent = sent_at(true, 0, 500);
        assert!(sent.len() >= 47);
        assert!(
            sent.windows(2).skip(5).all(|w| w[1] - w[0] == 10),
            "{sent:?}"
        );
    }

    #[test]
    fn what_waited_for_a_session_goes_out_at_once_however_short() {
        let mut pace = SendPace::new(8 * UPLINK_CHUNK_SAMPLES, 4);
        pace.set_steady(true);
        pace.block_elapsed(3, true);
        pace.chunk_sent();
        pace.block_elapsed(2, false);
        pace.block_elapsed(2, false);
        pace.block_elapsed(2, false);
        assert!(pace.allows_chunk());
    }

    #[test]
    fn catching_up_too_long_is_something_else() {
        let mut pace = SendPace::new(8 * UPLINK_CHUNK_SAMPLES, 4);
        pace.set_steady(true);
        pace.block_elapsed(15, false);
        assert!(pace.is_catching_up());
        for _ in 0..CATCHING_UP_MAX {
            pace.block_elapsed(15, false);
        }
        assert!(!pace.is_catching_up(), "nothing goes out");
        pace.set_steady(false);
        pace.block_elapsed(15, false);
        assert!(!pace.is_catching_up());
    }

    #[test]
    fn steady_catches_up_what_was_held_first() {
        let sent = sent_at(true, 28, 500);
        // Never two at once, the first 2.8 s in about a second.
        assert!(sent.windows(2).all(|w| w[1] > w[0]));
        assert!(sent[28] < 90, "{sent:?}");
        assert!(sent[40..].windows(2).all(|w| w[1] - w[0] == 10), "{sent:?}");
    }
}
