//! Whether the application is exiting ("Quit", or a restart for an
//! update): its windows then close for good and are never brought back.

use std::sync::atomic::{AtomicBool, Ordering};

/// Set once the application has been asked to exit.
#[derive(Debug, Default)]
pub struct Exiting(AtomicBool);

impl Exiting {
    /// The application is exiting.
    pub fn mark(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Whether the application is exiting.
    pub fn is_marked(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marked_once_for_good() {
        let exiting = Exiting::default();
        assert!(!exiting.is_marked());
        exiting.mark();
        exiting.mark();
        assert!(exiting.is_marked());
    }
}
