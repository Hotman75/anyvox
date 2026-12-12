//! Closure for client inactivity, as documented (`1008` after 120 s without
//! input). Not observed on the real service: 200 s without sending did not
//! close the session.

use std::time::Duration;

/// Closes with `1008` when no audio arrived for `timeout` (scenario time).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdleBehavior {
    /// Time without client audio before closing.
    pub timeout: Duration,
}

impl IdleBehavior {
    /// The documented 120 s.
    pub fn documented() -> Self {
        Self {
            timeout: Duration::from_secs(120),
        }
    }
}
