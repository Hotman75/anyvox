//! Thresholds of the connection quality (see
//! [`ConnectionMonitor`](crate::metrics::connection::ConnectionMonitor)).

use std::time::Duration;

/// When a connection is judged weak, then unavailable, then normal again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionThresholds {
    /// A latency measurement above this is a slow answer. Measured first
    /// sounds came 1.6 to 2.7 s after speech: 4 s is well past that.
    pub slow_latency: Duration,
    /// Slow answers in a row from which translation is shown as late: a
    /// single one (a long sentence, a pause) says nothing.
    pub slow_answers: u32,
    /// Translated audio waiting to be played beyond this: translation is
    /// falling behind.
    pub max_backlog: Duration,
    /// How long the backlog must stay beyond `max_backlog` to be shown.
    pub backlog_lasting: Duration,
    /// How long a late translation stays shown once the backlog is gone.
    pub backlog_recovery: Duration,
    /// This many connection losses within `reconnect_window` make the
    /// connection weak.
    pub reconnects: u32,
    /// Window counting connection losses.
    pub reconnect_window: Duration,
    /// Chunks waiting to be sent beyond this (100 ms each): the audio piles
    /// up before the service.
    pub max_queued_chunks: usize,
    /// Failed attempts in a row, without any session becoming ready, after
    /// which translation is shown as impossible.
    pub unavailable_after: u32,
    /// How long the connection stays shown as weak after the last sign.
    pub recovery: Duration,
}

impl Default for ConnectionThresholds {
    fn default() -> Self {
        Self {
            slow_latency: Duration::from_secs(4),
            slow_answers: 2,
            max_backlog: Duration::from_secs(4),
            backlog_lasting: Duration::from_secs(3),
            backlog_recovery: Duration::from_secs(5),
            reconnects: 3,
            reconnect_window: Duration::from_secs(120),
            max_queued_chunks: 10,
            unavailable_after: 2,
            recovery: Duration::from_secs(15),
        }
    }
}
