//! Signal that starts the replay of the input file.
//!
//! The engine reads the file source from the moment it opens it, before
//! translation is switched on. The source delivers silence until the gate
//! opens, so the first words of the file reach a translating engine.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Shared between the `run` command, which opens it once translation is on,
/// and the file source, which waits for it.
#[derive(Clone, Debug, Default)]
pub struct ReplayGate(Arc<AtomicBool>);

impl ReplayGate {
    /// A closed gate.
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets the replay start.
    pub fn open(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Whether the replay may start.
    pub fn is_open(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}
