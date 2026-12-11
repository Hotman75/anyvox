//! Health of an audio stream, shared by sources and sinks.

use crate::error::ErrorCode;

/// Lifecycle state of an audio stream.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StreamState {
    /// Opened, no audio exchanged yet.
    #[default]
    Starting,
    /// Exchanging audio.
    Running,
    /// The device or application went away; the adapter is reattaching.
    Recovering,
    /// Stopped for good; the stream must be reopened.
    Failed(ErrorCode),
}

/// Snapshot of a stream's health.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct StreamHealth {
    /// Current state.
    pub state: StreamState,
    /// Samples lost since opening: dropped on a full buffer (source) or
    /// replaced by silence on an empty buffer (sink).
    pub glitched_samples: u64,
}
