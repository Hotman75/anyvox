//! State of the recording kept in memory in the "speak" mode with a file as
//! output: the audio waits there until the user saves or discards it.

use std::time::Duration;

/// Where the recording stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RecordingState {
    /// Nothing kept.
    #[default]
    Empty,
    /// Translated voice is being kept.
    Recording,
    /// Stopped and kept, waiting to be saved or discarded.
    Ready,
}

/// The recording, as published.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RecordingSnapshot {
    /// Where it stands.
    pub state: RecordingState,
    /// Translated voice kept, in whole seconds while recording.
    pub duration: Duration,
    /// The application is writing it to a file (between
    /// [`EngineCommand::SetRecordingSaving`](crate::api::command::EngineCommand::SetRecordingSaving)
    /// on and off).
    pub saving: bool,
}
