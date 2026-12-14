//! Places successive 10 ms blocks on the clock for the sound traces.
//!
//! Blocks are dated from their capture, with some jitter (device buffers,
//! catch-up runs). Dated one by one, two blocks may fall in one 20 ms window
//! and leave the next one empty. A stream of blocks is rather placed end to
//! end, one block after the other, and set back on its own date only when
//! it drifts by more than [`RESYNC`] (a pause, a stall).

use std::time::Duration;

use crate::audio::format::BLOCK_DURATION;
use crate::ports::clock::Timestamp;

/// Drift from the block's own date beyond which the placement restarts there.
pub const RESYNC: Duration = Duration::from_millis(40);

/// End-to-end placement of one stream of blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockClock {
    /// Where the next block goes, if any came yet.
    next: Option<Duration>,
    /// Where the last block went.
    last: Option<Duration>,
}

impl BlockClock {
    /// A clock that has placed nothing yet.
    pub const fn new() -> Self {
        Self {
            next: None,
            last: None,
        }
    }

    /// Places the block dated `at`; returns its start since the clock's origin.
    pub fn place(&mut self, at: Timestamp) -> Duration {
        let at = at.since_origin();
        let start = match self.next {
            Some(next) if next.abs_diff(at) <= RESYNC => next,
            _ => at,
        };
        self.next = Some(start.saturating_add(BLOCK_DURATION));
        self.last = Some(start);
        start
    }

    /// Start of the last block placed.
    pub fn last(&self) -> Option<Duration> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn jittery_blocks_are_placed_end_to_end() {
        let mut clock = BlockClock::new();
        let placed: Vec<u128> = [100, 113, 118, 134, 139]
            .into_iter()
            .map(|ms| clock.place(at(ms)).as_millis())
            .collect();
        assert_eq!(placed, [100, 110, 120, 130, 140]);
        assert_eq!(clock.last(), Some(Duration::from_millis(140)));
    }

    #[test]
    fn a_pause_restarts_on_the_block_date() {
        let mut clock = BlockClock::new();
        clock.place(at(100));
        assert_eq!(clock.place(at(500)), Duration::from_millis(500));
        assert_eq!(clock.place(at(450)), Duration::from_millis(450));
    }
}
