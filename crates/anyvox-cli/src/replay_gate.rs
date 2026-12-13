//! Signal that starts the replay of the input file.
//!
//! The engine reads the file source from the moment it opens it, before
//! translation is switched on. The source delivers silence until the gate
//! opens, so the first words of the file reach a translating engine. The
//! source then records when the first sample of the file was "captured",
//! the origin of the end-to-end measurements.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

#[derive(Debug, Default)]
struct GateState {
    open: AtomicBool,
    started_at: OnceLock<Instant>,
}

/// Shared between the `run` command, which opens it once translation is on,
/// and the file source, which waits for it.
#[derive(Clone, Debug, Default)]
pub struct ReplayGate(Arc<GateState>);

impl ReplayGate {
    /// A closed gate.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets the replay start.
    pub fn open(&self) {
        self.0.open.store(true, Ordering::Release);
    }

    /// Whether the replay may start.
    pub fn is_open(&self) -> bool {
        self.0.open.load(Ordering::Acquire)
    }

    /// Records the capture instant of the file's first sample; only the
    /// first call counts (a reopened source does not move the origin).
    pub fn mark_started(&self, at: Instant) {
        let _ = self.0.started_at.set(at);
    }

    /// Capture instant of the file's first sample, once the replay began.
    pub fn started_at(&self) -> Option<Instant> {
        self.0.started_at.get().copied()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn keeps_the_first_start() {
        let gate = ReplayGate::new();
        assert!(!gate.is_open());
        assert_eq!(gate.started_at(), None);
        gate.open();
        let first = Instant::now();
        gate.clone().mark_started(first);
        gate.mark_started(first + Duration::from_secs(1));
        assert!(gate.is_open());
        assert_eq!(gate.started_at(), Some(first));
    }
}
