//! Locks onto the delay of the echo path.
//!
//! The delay between what we play and its return through the call is a
//! property of the call path: it stays the same for a while. A delay is
//! locked only once the same one (within [`DELAY_TOLERANCE`] steps) was
//! found best on [`CONFIRM_BLOCKS`] audible blocks in a row; two unrelated
//! voices make the best delay jump around and never lock. Once locked, the
//! delay is kept until another one is confirmed or the lock is reset.

/// Audible blocks in a row on which a delay must be found best (150 ms).
pub const CONFIRM_BLOCKS: u32 = 15;

/// Steps two delays may differ by and still count as the same (the caller
/// counts delays in half blocks: one block).
pub const DELAY_TOLERANCE: usize = 2;

/// The echo path delay, once confirmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DelayLock {
    candidate: Option<usize>,
    confirmations: u32,
    locked: Option<usize>,
}

impl DelayLock {
    /// The confirmed delay, in blocks.
    pub fn delay(&self) -> Option<usize> {
        self.locked
    }

    /// Records the best delay found on an audible block (`None`: none
    /// matched well enough).
    pub fn observe(&mut self, best: Option<usize>) {
        let Some(delay) = best else {
            self.candidate = None;
            self.confirmations = 0;
            return;
        };
        match self.candidate {
            Some(candidate) if candidate.abs_diff(delay) <= DELAY_TOLERANCE => {
                self.confirmations = self.confirmations.saturating_add(1);
            }
            _ => self.confirmations = 1,
        }
        self.candidate = Some(delay);
        if self.confirmations >= CONFIRM_BLOCKS {
            self.locked = Some(delay);
        }
    }

    /// Forgets the delay and any candidate.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_after_the_same_delay_in_a_row() {
        let mut lock = DelayLock::default();
        for _ in 1..CONFIRM_BLOCKS {
            lock.observe(Some(40));
        }
        assert_eq!(lock.delay(), None);
        lock.observe(Some(42));
        assert_eq!(lock.delay(), Some(42));
    }

    #[test]
    fn jumping_delays_never_lock() {
        let mut lock = DelayLock::default();
        for i in 0..100 {
            lock.observe(Some((i * 37) % 460));
        }
        assert_eq!(lock.delay(), None);
    }

    #[test]
    fn a_miss_restarts_the_count_but_keeps_the_lock() {
        let mut lock = DelayLock::default();
        for _ in 0..CONFIRM_BLOCKS {
            lock.observe(Some(20));
        }
        lock.observe(None);
        for _ in 1..CONFIRM_BLOCKS {
            lock.observe(Some(90));
        }
        assert_eq!(lock.delay(), Some(20));
        lock.observe(Some(90));
        assert_eq!(lock.delay(), Some(90));
        lock.reset();
        assert_eq!(lock.delay(), None);
    }
}
