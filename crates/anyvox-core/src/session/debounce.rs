//! Debounce of configuration changes: a burst of changes (language picked
//! with the arrow keys, for example) takes effect once, after it settles.

use std::time::Duration;

use crate::ports::clock::Timestamp;

/// A configuration change waiting for the burst to settle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConfigDebounce {
    due: Option<Timestamp>,
}

impl ConfigDebounce {
    /// The configuration changed at `now`; any earlier change waits with it.
    pub fn changed(&mut self, now: Timestamp, delay: Duration) {
        self.due = Some(now + delay);
    }

    /// Whether a change is waiting.
    pub fn is_pending(&self) -> bool {
        self.due.is_some()
    }

    /// Takes the waiting change if it is due at `now`.
    pub fn take_due(&mut self, now: Timestamp) -> bool {
        if self.due.is_some_and(|due| now >= due) {
            self.due = None;
            return true;
        }
        false
    }

    /// Drops the waiting change: a session opened from now on already uses
    /// the new configuration.
    pub fn clear(&mut self) {
        self.due = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ms: u64) -> Timestamp {
        Timestamp::from_origin(Duration::from_millis(ms))
    }

    #[test]
    fn a_burst_takes_effect_once_after_it_settles() {
        let delay = Duration::from_millis(400);
        let mut debounce = ConfigDebounce::default();
        for ms in [0, 100, 200, 300] {
            debounce.changed(at(ms), delay);
            assert!(!debounce.take_due(at(ms)));
        }
        assert!(!debounce.take_due(at(699)));
        assert!(debounce.take_due(at(700)));
        assert!(!debounce.take_due(at(800)));
        debounce.changed(at(900), delay);
        debounce.clear();
        assert!(!debounce.is_pending());
    }
}
