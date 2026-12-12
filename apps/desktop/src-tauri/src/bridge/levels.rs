//! Level meters: which windows listen, and the 30 Hz cap.
//!
//! The engine computes levels only while at least one window is subscribed;
//! a destroyed window is unsubscribed by the shell, since it can no longer
//! do it itself.

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyvox_core::api::command::EngineCommand;
use anyvox_core::engine::handle::EngineHandle;

use crate::error::ShellError;

/// Shortest time between two level frames sent to the interface: a little
/// under 1/30 s, so frames the engine paces at 30 Hz are never dropped while
/// bursts (after a stall) are.
pub const MIN_LEVELS_INTERVAL: Duration = Duration::from_millis(30);

/// Windows subscribed to the levels. The engine is told to emit levels when
/// the first window subscribes and to stop when the last one leaves.
#[derive(Debug)]
pub struct LevelSubscriptions {
    engine: EngineHandle,
    windows: Mutex<HashSet<String>>,
}

impl LevelSubscriptions {
    /// No window subscribed.
    pub fn new(engine: EngineHandle) -> Self {
        Self {
            engine,
            windows: Mutex::new(HashSet::new()),
        }
    }

    /// Subscribes the window labelled `window`.
    pub fn subscribe(&self, window: &str) -> Result<(), ShellError> {
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        let first = windows.is_empty();
        windows.insert(window.to_owned());
        if first {
            self.tell_engine(true)?;
        }
        Ok(())
    }

    /// Unsubscribes the window labelled `window` (no effect if it was not).
    pub fn unsubscribe(&self, window: &str) -> Result<(), ShellError> {
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        if windows.remove(window) && windows.is_empty() {
            self.tell_engine(false)?;
        }
        Ok(())
    }

    /// Whether any window is subscribed.
    pub fn is_active(&self) -> bool {
        !self
            .windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    /// Labels of the subscribed windows: level frames go to these only.
    pub fn windows(&self) -> Vec<String> {
        self.windows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .cloned()
            .collect()
    }

    fn tell_engine(&self, subscribed: bool) -> Result<(), ShellError> {
        if self
            .engine
            .send(EngineCommand::SetLevelsSubscribed(subscribed))
        {
            Ok(())
        } else {
            Err(ShellError::EngineStopped)
        }
    }
}

/// Lets a level frame through only if [`MIN_LEVELS_INTERVAL`] has passed
/// since the last one.
#[derive(Debug, Default)]
pub struct LevelThrottle {
    last: Option<Instant>,
}

impl LevelThrottle {
    /// Whether a frame may go out at `now`; if so, `now` becomes the last.
    pub fn allow(&mut self, now: Instant) -> bool {
        let due = self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) >= MIN_LEVELS_INTERVAL);
        if due {
            self.last = Some(now);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttle_caps_the_rate() {
        let mut throttle = LevelThrottle::default();
        let start = Instant::now();
        assert!(throttle.allow(start));
        assert!(!throttle.allow(start + Duration::from_millis(10)));
        assert!(!throttle.allow(start + Duration::from_millis(29)));
        assert!(throttle.allow(start + MIN_LEVELS_INTERVAL));
        // One second of frames every millisecond: about 33 go out.
        let mut throttle = LevelThrottle::default();
        let sent = (0..1_000)
            .filter(|ms| throttle.allow(start + Duration::from_millis(*ms)))
            .count();
        assert!((30..=34).contains(&sent), "{sent} frames");
    }
}
