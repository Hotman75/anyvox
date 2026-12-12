//! Detects a connection that died without closing: data was sent, and the
//! server has said nothing for too long since.
//!
//! Armed only while something sent is unanswered: a session where neither
//! side talks (the user is silent and the core sends nothing) is never cut.
//! WebSocket pings are not used: the documentation says they do not reset
//! the service's inactivity timer, and whether the service answers them
//! has not been observed.

use std::time::Duration;

use tokio::time::Instant;

/// Deadline for the server's next frame.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResponseWatchdog {
    timeout: Duration,
    waiting_since: Option<Instant>,
}

impl ResponseWatchdog {
    pub(crate) fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            waiting_since: None,
        }
    }

    /// A frame was sent at `now`; arms the watchdog unless already armed.
    pub(crate) fn on_sent(&mut self, now: Instant) {
        self.waiting_since.get_or_insert(now);
    }

    /// Any frame (data, ping, pong) arrived: the connection is alive.
    pub(crate) fn on_received(&mut self) {
        self.waiting_since = None;
    }

    /// When the connection counts as lost, if armed.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.waiting_since.map(|since| since + self.timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armed_by_the_first_unanswered_send_only() {
        let timeout = Duration::from_secs(30);
        let mut watchdog = ResponseWatchdog::new(timeout);
        assert_eq!(watchdog.deadline(), None);
        let first = Instant::now();
        watchdog.on_sent(first);
        watchdog.on_sent(first + Duration::from_secs(10));
        assert_eq!(watchdog.deadline(), Some(first + timeout));
        watchdog.on_received();
        assert_eq!(watchdog.deadline(), None);
        let later = first + Duration::from_secs(20);
        watchdog.on_sent(later);
        assert_eq!(watchdog.deadline(), Some(later + timeout));
    }
}
