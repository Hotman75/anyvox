//! Lock-free single-producer single-consumer ring buffer.
//!
//! Used between an audio thread and the processing thread. Memory is
//! allocated once, by [`sample_ring`]; afterwards pushing and popping never
//! allocate, lock, block or log. A full ring keeps what it holds, rejects the
//! samples that do not fit and counts them ([`RingProducer::overflowed`]).
//!
//! Samples are stored as `f32` bit patterns in `AtomicU32` slots, so the ring
//! needs no `unsafe` code. Positions are monotonic counters compared with
//! wrapping arithmetic.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

struct Shared {
    slots: Box<[AtomicU32]>,
    /// Samples ever written; only the producer stores it.
    write_pos: AtomicUsize,
    /// Samples ever read; only the consumer stores it.
    read_pos: AtomicUsize,
    /// Samples rejected because the ring was full.
    overflowed: AtomicU64,
}

impl Shared {
    fn capacity(&self) -> usize {
        self.slots.len()
    }

    fn len(&self) -> usize {
        self.write_pos
            .load(Ordering::Acquire)
            .wrapping_sub(self.read_pos.load(Ordering::Acquire))
    }
}

/// Writing end of a sample ring. Owned by exactly one thread at a time.
pub struct RingProducer {
    shared: Arc<Shared>,
}

/// Reading end of a sample ring. Owned by exactly one thread at a time.
pub struct RingConsumer {
    shared: Arc<Shared>,
}

/// Creates a ring holding up to `capacity` samples (at least one).
///
/// This is the only allocation: create rings when a stream opens, never on
/// an audio path.
pub fn sample_ring(capacity: usize) -> (RingProducer, RingConsumer) {
    let capacity = capacity.max(1);
    let shared = Arc::new(Shared {
        slots: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
        write_pos: AtomicUsize::new(0),
        read_pos: AtomicUsize::new(0),
        overflowed: AtomicU64::new(0),
    });
    (
        RingProducer {
            shared: Arc::clone(&shared),
        },
        RingConsumer { shared },
    )
}

impl RingProducer {
    /// Appends as many samples from `samples` as fit and returns how many
    /// were taken. The rest is dropped and counted. Never blocks.
    pub fn push(&mut self, samples: &[f32]) -> usize {
        let shared = &*self.shared;
        let write = shared.write_pos.load(Ordering::Relaxed);
        let read = shared.read_pos.load(Ordering::Acquire);
        let free = shared.capacity() - write.wrapping_sub(read);
        let taken = samples.len().min(free);
        let capacity = shared.capacity();
        for (offset, sample) in samples[..taken].iter().enumerate() {
            let slot = write.wrapping_add(offset) % capacity;
            shared.slots[slot].store(sample.to_bits(), Ordering::Relaxed);
        }
        shared
            .write_pos
            .store(write.wrapping_add(taken), Ordering::Release);
        let dropped = samples.len() - taken;
        if dropped > 0 {
            shared
                .overflowed
                .fetch_add(dropped as u64, Ordering::Relaxed);
        }
        taken
    }

    /// Room left, in samples.
    pub fn free(&self) -> usize {
        self.shared.capacity() - self.shared.len()
    }

    /// Maximum number of samples the ring holds.
    pub fn capacity(&self) -> usize {
        self.shared.capacity()
    }

    /// Samples dropped so far because the ring was full.
    pub fn overflowed(&self) -> u64 {
        self.shared.overflowed.load(Ordering::Relaxed)
    }
}

impl RingConsumer {
    /// Moves up to `out.len()` samples into `out`, oldest first, and returns
    /// how many were written. Returns 0 when empty. Never blocks.
    pub fn pop(&mut self, out: &mut [f32]) -> usize {
        let shared = &*self.shared;
        let read = shared.read_pos.load(Ordering::Relaxed);
        let write = shared.write_pos.load(Ordering::Acquire);
        let available = write.wrapping_sub(read);
        let count = out.len().min(available);
        let capacity = shared.capacity();
        for (offset, sample) in out[..count].iter_mut().enumerate() {
            let slot = read.wrapping_add(offset) % capacity;
            *sample = f32::from_bits(shared.slots[slot].load(Ordering::Relaxed));
        }
        shared
            .read_pos
            .store(read.wrapping_add(count), Ordering::Release);
        count
    }

    /// Drops up to `count` of the oldest samples and returns how many were dropped.
    pub fn discard(&mut self, count: usize) -> usize {
        let shared = &*self.shared;
        let read = shared.read_pos.load(Ordering::Relaxed);
        let write = shared.write_pos.load(Ordering::Acquire);
        let dropped = count.min(write.wrapping_sub(read));
        shared
            .read_pos
            .store(read.wrapping_add(dropped), Ordering::Release);
        dropped
    }

    /// Samples ready to be read.
    pub fn len(&self) -> usize {
        self.shared.len()
    }

    /// Whether no sample is ready.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Maximum number of samples the ring holds.
    pub fn capacity(&self) -> usize {
        self.shared.capacity()
    }

    /// Samples dropped so far by the producer because the ring was full.
    pub fn overflowed(&self) -> u64 {
        self.shared.overflowed.load(Ordering::Relaxed)
    }
}

impl fmt::Debug for RingProducer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RingProducer")
            .field("capacity", &self.capacity())
            .field("free", &self.free())
            .field("overflowed", &self.overflowed())
            .finish()
    }
}

impl fmt::Debug for RingConsumer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RingConsumer")
            .field("capacity", &self.capacity())
            .field("len", &self.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_order_across_wrap() {
        let (mut tx, mut rx) = sample_ring(4);
        let mut out = [0.0; 3];
        for round in 0..10 {
            let base = round as f32 * 3.0;
            assert_eq!(tx.push(&[base, base + 1.0, base + 2.0]), 3);
            assert_eq!(rx.pop(&mut out), 3);
            assert_eq!(out, [base, base + 1.0, base + 2.0]);
        }
        assert_eq!(tx.overflowed(), 0);
    }

    #[test]
    fn overflow_is_counted_and_never_blocks() {
        let (mut tx, mut rx) = sample_ring(3);
        assert_eq!(tx.push(&[1.0, 2.0]), 2);
        assert_eq!(tx.push(&[3.0, 4.0, 5.0]), 1);
        assert_eq!(tx.push(&[6.0]), 0);
        assert_eq!(tx.overflowed(), 3);
        assert_eq!(rx.overflowed(), 3);
        let mut out = [0.0; 5];
        assert_eq!(rx.pop(&mut out), 3);
        assert_eq!(&out[..3], &[1.0, 2.0, 3.0]);
        assert_eq!(rx.pop(&mut out), 0);
    }

    #[test]
    fn discard_drops_oldest() {
        let (mut tx, mut rx) = sample_ring(8);
        tx.push(&[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(rx.discard(3), 3);
        assert_eq!(rx.len(), 1);
        assert_eq!(rx.discard(9), 1);
        assert!(rx.is_empty());
        assert_eq!(tx.free(), 8);
    }

    #[test]
    fn works_across_threads() {
        let (mut tx, mut rx) = sample_ring(64);
        let total = 100_000;
        let producer = std::thread::spawn(move || {
            let mut next = 0;
            while next < total {
                let end = (next + 17).min(total);
                let chunk: Vec<f32> = (next..end).map(|v| v as f32).collect();
                let taken = tx.push(&chunk);
                if taken == 0 {
                    std::thread::yield_now();
                }
                next += taken;
            }
            tx.overflowed()
        });
        let mut expected = 0;
        let mut out = [0.0; 23];
        while expected < total {
            let n = rx.pop(&mut out);
            if n == 0 {
                std::thread::yield_now();
            }
            for sample in &out[..n] {
                assert_eq!(*sample, expected as f32);
                expected += 1;
            }
        }
        // Rejected pushes are retried by this producer, so drops are counted
        // but no sample is lost or reordered.
        let _overflowed = producer.join().unwrap();
    }
}
