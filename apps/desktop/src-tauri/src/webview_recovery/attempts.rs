//! How often a window may be brought back: at most [`MAX_ATTEMPTS`] times
//! in [`PERIOD`], so a web view that fails again at once is not reloaded or
//! rebuilt in a loop. A reload asked again within [`RELOAD_ECHO`] is the
//! same failure told twice (a hung page, then gone): ignored.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::failure::Recovery;

/// Most recoveries of one window within [`PERIOD`].
pub const MAX_ATTEMPTS: usize = 3;

/// Span over which recoveries are counted.
pub const PERIOD: Duration = Duration::from_secs(60);

/// Shortest time between two reloads of one window: a second one asked
/// sooner answers the same failure.
pub const RELOAD_ECHO: Duration = Duration::from_secs(2);

/// Whether a recovery is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Made, and counted.
    Go,
    /// A reload asked again too soon: the one under way answers it.
    TooSoon,
    /// Too many recoveries lately.
    GivenUp,
}

/// Recoveries of one window within the last [`PERIOD`].
#[derive(Debug, Default)]
pub struct Attempts {
    made: VecDeque<Instant>,
    last_reload: Option<Instant>,
}

impl Attempts {
    /// Whether `recovery` is made at `now`; counted if so.
    pub fn decide(&mut self, recovery: Recovery, now: Instant) -> Decision {
        let reload = recovery == Recovery::Reload;
        let echo = self
            .last_reload
            .is_some_and(|last| now.saturating_duration_since(last) < RELOAD_ECHO);
        if reload && echo {
            return Decision::TooSoon;
        }
        if !self.try_take(now) {
            return Decision::GivenUp;
        }
        if reload {
            self.last_reload = Some(now);
        }
        Decision::Go
    }

    /// Counts a recovery at `now` and returns `true`, unless
    /// [`MAX_ATTEMPTS`] were already made within [`PERIOD`] before it.
    pub fn try_take(&mut self, now: Instant) -> bool {
        while self
            .made
            .front()
            .is_some_and(|&made| now.saturating_duration_since(made) >= PERIOD)
        {
            self.made.pop_front();
        }
        if self.made.len() >= MAX_ATTEMPTS {
            return false;
        }
        self.made.push_back(now);
        true
    }
}

/// Recoveries of every window, by label. Kept by the application: a rebuilt
/// window counts with the one it replaces.
#[derive(Debug, Default)]
pub struct RecoveryAttempts(Mutex<HashMap<String, Attempts>>);

impl RecoveryAttempts {
    /// [`Attempts::decide`] for the window labelled `window`.
    pub fn decide(&self, window: &str, recovery: Recovery, now: Instant) -> Decision {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(window.to_owned())
            .or_default()
            .decide(recovery, now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_attempts_in_a_minute_then_none() {
        let start = Instant::now();
        let mut attempts = Attempts::default();
        assert!(attempts.try_take(start));
        assert!(attempts.try_take(start + Duration::from_secs(10)));
        assert!(attempts.try_take(start + Duration::from_secs(20)));
        assert!(!attempts.try_take(start + Duration::from_secs(30)));
        assert!(!attempts.try_take(start + Duration::from_secs(59)));
    }

    #[test]
    fn an_attempt_older_than_a_minute_no_longer_counts() {
        let start = Instant::now();
        let mut attempts = Attempts::default();
        for second in [0, 10, 20] {
            assert!(attempts.try_take(start + Duration::from_secs(second)));
        }
        // The first one is a minute old: one more is allowed, not two.
        assert!(attempts.try_take(start + PERIOD));
        assert!(!attempts.try_take(start + PERIOD));
        assert!(attempts.try_take(start + PERIOD + Duration::from_secs(10)));
    }

    #[test]
    fn a_refused_attempt_is_not_counted() {
        let start = Instant::now();
        let mut attempts = Attempts::default();
        for _ in 0..MAX_ATTEMPTS {
            assert!(attempts.try_take(start));
        }
        for second in 1..30 {
            assert!(!attempts.try_take(start + Duration::from_secs(second)));
        }
        assert!(attempts.try_take(start + PERIOD));
    }

    #[test]
    fn each_window_has_its_own_attempts() {
        let start = Instant::now();
        let attempts = RecoveryAttempts::default();
        for _ in 0..MAX_ATTEMPTS {
            assert_eq!(
                attempts.decide("main", Recovery::Recreate, start),
                Decision::Go
            );
        }
        assert_eq!(
            attempts.decide("main", Recovery::Recreate, start),
            Decision::GivenUp
        );
        assert_eq!(
            attempts.decide("bubble", Recovery::Recreate, start),
            Decision::Go
        );
    }

    #[test]
    fn a_reload_asked_again_at_once_is_one_attempt() {
        let start = Instant::now();
        let mut attempts = Attempts::default();
        assert_eq!(attempts.decide(Recovery::Reload, start), Decision::Go);
        let soon = start + Duration::from_millis(1500);
        assert_eq!(attempts.decide(Recovery::Reload, soon), Decision::TooSoon);
        // Not counted: two more are still allowed in the minute.
        let later = start + RELOAD_ECHO;
        assert_eq!(attempts.decide(Recovery::Reload, later), Decision::Go);
        let last = later + RELOAD_ECHO;
        assert_eq!(attempts.decide(Recovery::Reload, last), Decision::Go);
        let after = last + RELOAD_ECHO;
        assert_eq!(attempts.decide(Recovery::Reload, after), Decision::GivenUp);
    }

    #[test]
    fn a_dead_browser_soon_after_a_reload_is_still_rebuilt() {
        let start = Instant::now();
        let mut attempts = Attempts::default();
        assert_eq!(attempts.decide(Recovery::Reload, start), Decision::Go);
        let soon = start + Duration::from_millis(100);
        assert_eq!(attempts.decide(Recovery::Recreate, soon), Decision::Go);
    }
}
