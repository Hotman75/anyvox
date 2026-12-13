//! The "speak" recording kept in memory, and the outcome of saving it.
//! Never a path: only a file name the user typed or accepted.

use anyvox_core::api::recording::{RecordingSnapshot, RecordingState};
use serde::Serialize;

use crate::dto::millis;

/// Where the recording stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingDto {
    /// `empty`, `recording` or `ready` (stopped, waiting to be saved or
    /// discarded).
    pub state: &'static str,
    /// Translated voice kept, in milliseconds (whole seconds while
    /// recording).
    pub duration_ms: u64,
    /// It is being written to a file: starting again waits.
    pub saving: bool,
}

impl From<RecordingSnapshot> for RecordingDto {
    fn from(recording: RecordingSnapshot) -> Self {
        let state = match recording.state {
            RecordingState::Empty => "empty",
            RecordingState::Recording => "recording",
            RecordingState::Ready => "ready",
        };
        Self {
            state,
            duration_ms: millis(recording.duration),
            saving: recording.saving,
        }
    }
}

/// What `save_recording` did. A failure is an error code instead.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "camelCase")]
pub enum SaveRecordingDto {
    /// Written; the recording was released.
    #[serde(rename_all = "camelCase")]
    Saved {
        /// Name of the file (never its folder).
        file_name: String,
    },
    /// The user closed the dialog: the recording is kept.
    Cancelled,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn recording_is_named_in_camel_case() {
        let dto = RecordingDto::from(RecordingSnapshot {
            state: RecordingState::Ready,
            duration: Duration::from_millis(12_345),
            saving: true,
        });
        assert_eq!(
            serde_json::to_value(dto).unwrap(),
            json!({ "state": "ready", "durationMs": 12_345, "saving": true })
        );
        assert_eq!(
            RecordingDto::from(RecordingSnapshot::default()).state,
            "empty"
        );
    }

    #[test]
    fn outcomes_are_tagged() {
        assert_eq!(
            serde_json::to_value(SaveRecordingDto::Cancelled).unwrap(),
            json!({ "outcome": "cancelled" })
        );
        let saved = SaveRecordingDto::Saved {
            file_name: "Anyvox 13-12 14h05.wav".to_owned(),
        };
        assert_eq!(
            serde_json::to_value(saved).unwrap(),
            json!({ "outcome": "saved", "fileName": "Anyvox 13-12 14h05.wav" })
        );
    }
}
