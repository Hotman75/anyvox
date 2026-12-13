//! Thresholds of the connection quality (see
//! [`ConnectionMonitor`](crate::metrics::connection::ConnectionMonitor)).

use std::time::Duration;

/// When a connection is judged weak, then unavailable, then normal again.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ConnectionThresholds {
    /// A latency measurement above this is a sign of a weak connection.
    /// Measured first sounds came 1.6 to 2.7 s after speech: 4 s is well
    /// past that.
    pub slow_latency: Duration,
    /// Translated audio waiting to be played beyond this: it arrives in
    /// bursts, late.
    pub max_backlog: Duration,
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
            max_backlog: Duration::from_secs(4),
            reconnects: 3,
            reconnect_window: Duration::from_secs(120),
            max_queued_chunks: 10,
            unavailable_after: 2,
            recovery: Duration::from_secs(15),
        }
    }
}
