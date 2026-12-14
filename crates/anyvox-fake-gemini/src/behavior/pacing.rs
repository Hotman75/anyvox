//! When translated blocks leave the fake: latency, real-time pace, bursts.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::time::Instant;

use crate::behavior::prng::SplitMix64;

/// Seed used when a scenario does not choose one.
pub const DEFAULT_SEED: u64 = 0x414E_5956_4F58;

/// Output pacing (scenario time).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pacing {
    /// Duration of one output block (observed: 0.25 s, 6 000 samples).
    pub block: Duration,
    /// Blocks sent together; 1 is the observed real-time pace.
    pub burst_blocks: usize,
    /// Delay between input and its translated output.
    pub latency: Duration,
    /// Largest random extra delay added to each block's delivery (each block
    /// gets 0..=`jitter`); blocks still leave in order. Zero: no jitter.
    pub jitter: Duration,
    /// Seed of the jitter generator: the same seed gives the same delays.
    pub seed: u64,
}

impl Default for Pacing {
    fn default() -> Self {
        Self {
            block: Duration::from_millis(250),
            burst_blocks: 1,
            latency: Duration::ZERO,
            jitter: Duration::ZERO,
            seed: DEFAULT_SEED,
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
    /// Largest extra delay per block (wall time); zero disables the jitter.
    jitter: Duration,
    rng: SplitMix64,
    /// Release time of the last queued block, so order is kept.
    last_ready: Option<Instant>,
}

impl Pacer {
    /// `block` is already converted to wall time.
    pub(crate) fn new(block: Duration, burst: usize) -> Self {
        Self {
            block,
            burst: burst.max(1),
            queue: VecDeque::new(),
            next_slot: None,
            jitter: Duration::ZERO,
            rng: SplitMix64::new(DEFAULT_SEED),
            last_ready: None,
        }
    }

    /// Adds a random delay of 0..=`max` (wall time) to each block, drawn
    /// from `seed`.
    pub(crate) fn with_jitter(mut self, max: Duration, seed: u64) -> Self {
        self.jitter = max;
        self.rng = SplitMix64::new(seed);
        self
    }

    pub(crate) fn push(&mut self, ready_at: Instant, block: Vec<i16>) {
        let mut ready_at = ready_at;
        if !self.jitter.is_zero() {
            let max = u64::try_from(self.jitter.as_nanos()).unwrap_or(u64::MAX);
            ready_at += Duration::from_nanos(self.rng.up_to(max));
            if let Some(last) = self.last_ready {
                ready_at = ready_at.max(last);
            }
            self.last_ready = Some(ready_at);
        }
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

    fn due_times(pacer: &mut Pacer, t0: Instant, count: usize) -> Vec<Duration> {
        for _ in 0..count {
            pacer.push(t0, vec![0; 4]);
        }
        let mut times = Vec::new();
        while let Some(due) = pacer.next_due() {
            assert_eq!(pacer.take_due(due).len(), 1);
            times.push(due - t0);
        }
        times
    }

    #[tokio::test]
    async fn same_seed_same_instants() {
        let t0 = Instant::now();
        let block = Duration::from_millis(250);
        let jitter = Duration::from_millis(150);
        let first = due_times(&mut Pacer::new(block, 1).with_jitter(jitter, 42), t0, 12);
        let second = due_times(&mut Pacer::new(block, 1).with_jitter(jitter, 42), t0, 12);
        let other = due_times(&mut Pacer::new(block, 1).with_jitter(jitter, 43), t0, 12);
        assert_eq!(first, second);
        assert_ne!(first, other);
        assert!(first.windows(2).all(|w| w[0] <= w[1]));
    }

    #[tokio::test]
    async fn zero_jitter_keeps_the_plain_instants() {
        let t0 = Instant::now();
        let block = Duration::from_millis(250);
        let plain = due_times(&mut Pacer::new(block, 1), t0, 6);
        let zero = due_times(
            &mut Pacer::new(block, 1).with_jitter(Duration::ZERO, 42),
            t0,
            6,
        );
        assert_eq!(plain, zero);
        let expected: Vec<Duration> = (0..6).map(|i| block * i).collect();
        assert_eq!(plain, expected);
    }
}
