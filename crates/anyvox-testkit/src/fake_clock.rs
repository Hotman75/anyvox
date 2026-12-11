//! Virtual clock driven by the test.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyvox_core::ports::clock::{Clock, Timestamp};

/// [`Clock`] that only moves when the test advances it. Clones share time.
#[derive(Clone, Debug, Default)]
pub struct FakeClock {
    nanos: Arc<AtomicU64>,
}

impl FakeClock {
    /// A clock at its origin.
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves time forward by `step`.
    pub fn advance(&self, step: Duration) {
        self.nanos.fetch_add(to_nanos(step), Ordering::SeqCst);
    }

    /// Sets the current time; it may move backwards only if the test asks.
    pub fn set(&self, now: Timestamp) {
        self.nanos
            .store(to_nanos(now.since_origin()), Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Timestamp {
        Timestamp::from_origin(Duration::from_nanos(self.nanos.load(Ordering::SeqCst)))
    }
}

fn to_nanos(duration: Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_at_origin_and_advances() {
        let clock = FakeClock::new();
        assert_eq!(clock.now(), Timestamp::ZERO);
        clock.advance(Duration::from_millis(10));
        clock.advance(Duration::from_secs(3_600));
        assert_eq!(
            clock.now().since_origin(),
            Duration::from_secs(3_600) + Duration::from_millis(10)
        );
    }

    #[test]
    fn clones_share_time() {
        let clock = FakeClock::new();
        let other = clock.clone();
        other.advance(Duration::from_secs(1));
        assert_eq!(clock.now().since_origin(), Duration::from_secs(1));
        clock.set(Timestamp::ZERO);
        assert_eq!(other.now(), Timestamp::ZERO);
    }
}
