//! When translated blocks leave the fake: latency, real-time pace, bursts.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::time::Instant;

/// Output pacing (scenario time).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pacing {
    /// Duration of one output block (observed: 0.25 s, 6 000 samples).
    pub block: Duration,
    /// Blocks sent together; 1 is the observed real-time pace.
    pub burst_blocks: usize,
    /// Delay between input and its translated output.
    pub latency: Duration,
}

impl Default for Pacing {
    fn default() -> Self {
        Self {
            block: Duration::from_millis(250),
            burst_blocks: 1,
            latency: Duration::ZERO,
        }
    }
}

/// Queue of output blocks released at the paced times (wall clock).
#[derive(Debug)]
pub(crate) struct Pacer {
    block: Duration,
    burst: usize,
    queue: VecDeque<(Instant, Vec<i16>)>,
    next_slot: Option<Instant>,
}

impl Pacer {
    /// `block` is already converted to wall time.
    pub(crate) fn new(block: Duration, burst: usize) -> Self {
        Self {
            block,
            burst: burst.max(1),
            queue: VecDeque::new(),
            next_slot: None,
        }
    }

    pub(crate) fn push(&mut self, ready_at: Instant, block: Vec<i16>) {
        self.queue.push_back((ready_at, block));
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// When the next group may leave, if any block is queued.
    pub(crate) fn next_due(&self) -> Option<Instant> {
        let (ready, _) = self.queue.front()?;
        Some(self.next_slot.map_or(*ready, |slot| slot.max(*ready)))
    }

    /// Blocks due at `now`, catching up if the timer fired late.
    pub(crate) fn take_due(&mut self, now: Instant) -> Vec<Vec<i16>> {
        let mut out = Vec::new();
        while let Some(slot) = self.next_due() {
            if slot > now {
                break;
            }
            let mut sent: u32 = 0;
            while (sent as usize) < self.burst {
                match self.queue.front() {
                    Some((ready, _)) if *ready <= now => {
                        if let Some((_, block)) = self.queue.pop_front() {
                            out.push(block);
                        }
                        sent += 1;
                    }
                    _ => break,
                }
            }
            self.next_slot = Some(slot + self.block * sent.max(1));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn real_time_releases_one_block_per_slot() {
        let t0 = Instant::now();
        let block = Duration::from_millis(250);
        let mut pacer = Pacer::new(block, 1);
        for _ in 0..3 {
            pacer.push(t0, vec![0; 4]);
        }
        assert_eq!(pacer.take_due(t0).len(), 1);
        assert_eq!(pacer.next_due(), Some(t0 + block));
        assert_eq!(pacer.take_due(t0 + block * 2).len(), 2);
        assert!(pacer.is_empty());
    }

    #[tokio::test]
    async fn bursts_release_groups() {
        let t0 = Instant::now();
        let block = Duration::from_millis(250);
        let mut pacer = Pacer::new(block, 4);
        for _ in 0..6 {
            pacer.push(t0, vec![0; 4]);
        }
        assert_eq!(pacer.take_due(t0).len(), 4);
        assert_eq!(pacer.next_due(), Some(t0 + block * 4));
        assert_eq!(pacer.take_due(t0 + block * 4).len(), 2);
    }
}
