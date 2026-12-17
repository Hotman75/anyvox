//! Renewal slot shared by every chain: one renewal at a time, so at most
//! three sessions are open together (one per direction, plus one replacement),
//! four while two voices heard at once are told apart.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Hands out a single renewal slot. Clones share the same slot.
#[derive(Clone, Debug, Default)]
pub struct RenewalGate {
    taken: Arc<AtomicBool>,
}

/// The renewal slot, given back when dropped.
#[derive(Debug)]
pub struct RenewalSlot {
    taken: Arc<AtomicBool>,
}

impl RenewalGate {
    /// A gate whose slot is free.
    pub fn new() -> Self {
        Self::default()
    }

    /// Takes the slot if it is free. Never blocks.
    pub fn try_acquire(&self) -> Option<RenewalSlot> {
        self.taken
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| RenewalSlot {
                taken: Arc::clone(&self.taken),
            })
    }

    /// Whether the slot is currently taken.
    pub fn is_taken(&self) -> bool {
        self.taken.load(Ordering::Acquire)
    }
}

impl Drop for RenewalSlot {
    fn drop(&mut self) {
        self.taken.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_holder_at_a_time() {
        let gate = RenewalGate::new();
        let other = gate.clone();
        let slot = gate.try_acquire().expect("free at first");
        assert!(other.is_taken());
        assert!(other.try_acquire().is_none());
        drop(slot);
        assert!(!gate.is_taken());
        assert!(other.try_acquire().is_some());
    }
}
