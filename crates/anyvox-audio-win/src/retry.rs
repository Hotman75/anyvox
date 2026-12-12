//! When to reopen a lost stream, and when to give up on it.

use std::time::{Duration, Instant};

/// Wait before the first reopening attempt after a loss.
const REOPEN_FIRST_DELAY: Duration = Duration::from_millis(250);

/// Longest wait between two attempts; the wait doubles up to it.
const REOPEN_MAX_DELAY: Duration = Duration::from_secs(5);

/// Failed attempts in a row after which the stream is declared failed.
const REOPEN_MAX_ATTEMPTS: u32 = 20;

/// Time after the first failed attempt past which the stream is declared
/// failed, whatever the number of attempts.
const REOPEN_DEADLINE: Duration = Duration::from_secs(60);

/// A run at least this long counts as a recovery: the next loss starts a new
/// series of attempts.
const STABLE_RUN: Duration = Duration::from_secs(10);

/// Spacing and limits of the reopening attempts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RetryPolicy {
    pub(crate) first_delay: Duration,
    pub(crate) max_delay: Duration,
    pub(crate) max_attempts: u32,
    pub(crate) deadline: Duration,
    pub(crate) stable_run: Duration,
}

/// The policy of every stream.
pub(crate) const RETRY_POLICY: RetryPolicy = RetryPolicy {
    first_delay: REOPEN_FIRST_DELAY,
    max_delay: REOPEN_MAX_DELAY,
    max_attempts: REOPEN_MAX_ATTEMPTS,
    deadline: REOPEN_DEADLINE,
    stable_run: STABLE_RUN,
};

// The real policy retries at least once and gives up within bounds.
const _: () = assert!(REOPEN_MAX_ATTEMPTS > 1);
const _: () = assert!(REOPEN_FIRST_DELAY.as_millis() <= REOPEN_MAX_DELAY.as_millis());
const _: () = assert!(REOPEN_DEADLINE.as_secs() >= REOPEN_MAX_DELAY.as_secs());

/// The current series of failed attempts.
#[derive(Debug)]
pub(crate) struct Recovery {
    policy: RetryPolicy,
    attempts: u32,
    since: Option<Instant>,
}

impl Recovery {
    pub(crate) fn new(policy: RetryPolicy) -> Self {
        Self {
            policy,
            attempts: 0,
            since: None,
        }
    }

    /// Ends the series after a stable run.
    pub(crate) fn reset(&mut self) {
        self.attempts = 0;
        self.since = None;
    }

    /// Records one failed attempt (a failed opening or a run lost early).
    /// Returns the wait before the next attempt, or `None` to give up.
    pub(crate) fn failed(&mut self) -> Option<Duration> {
        let since = *self.since.get_or_insert_with(Instant::now);
        self.attempts = self.attempts.saturating_add(1);
        if self.attempts >= self.policy.max_attempts || since.elapsed() >= self.policy.deadline {
            return None;
        }
        let doubling = 2_u32.saturating_pow(self.attempts - 1);
        Some(
            self.policy
                .first_delay
                .saturating_mul(doubling)
                .min(self.policy.max_delay),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(max_attempts: u32, deadline: Duration) -> RetryPolicy {
        RetryPolicy {
            first_delay: Duration::from_millis(250),
            max_delay: Duration::from_secs(1),
            max_attempts,
            deadline,
            stable_run: Duration::from_secs(1),
        }
    }

    #[test]
    fn waits_double_up_to_the_cap() {
        let mut recovery = Recovery::new(policy(10, Duration::from_secs(60)));
        let waits: Vec<_> = (0..5).map(|_| recovery.failed().unwrap()).collect();
        let ms = |n| Duration::from_millis(n);
        assert_eq!(waits, [ms(250), ms(500), ms(1000), ms(1000), ms(1000)]);
    }

    #[test]
    fn gives_up_after_the_last_attempt() {
        let mut recovery = Recovery::new(policy(3, Duration::from_secs(60)));
        assert!(recovery.failed().is_some());
        assert!(recovery.failed().is_some());
        assert!(recovery.failed().is_none());
    }

    #[test]
    fn gives_up_past_the_deadline() {
        let mut recovery = Recovery::new(policy(100, Duration::ZERO));
        assert!(recovery.failed().is_none());
    }

    #[test]
    fn a_reset_starts_a_new_series() {
        let mut recovery = Recovery::new(policy(2, Duration::from_secs(60)));
        assert!(recovery.failed().is_some());
        recovery.reset();
        assert_eq!(recovery.failed(), Some(Duration::from_millis(250)));
    }
}
