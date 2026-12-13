//! The recording of the "speak" mode to a file: kept in memory while the
//! mode translates, frozen when it stops, then lent to whoever writes it
//! (out of the 10 ms loop) until it is discarded or a new one starts. When
//! it reaches its bound, translation stops with
//! [`ErrorCode::RecordingFull`]. Translation still on its way when the
//! switch goes off is not kept.

use std::sync::Arc;
use std::time::Duration;

use crate::api::recording::{RecordingSnapshot, RecordingState};
use crate::api::reply::Reply;
use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::pipeline::recording::{RecordedAudio, Recording};

impl Engine {
    /// Starts a recording when the voice chain translates to memory (the
    /// previous one is replaced), freezes it when it stops.
    pub(super) fn sync_recording(&mut self) {
        let records = self.voice_to_memory() && self.outbound.is_active();
        let recording = self.outbound.recording().is_some();
        if records && !recording {
            self.recorded = None;
            self.outbound.start_recording();
        } else if !records && let Some(stopped) = self.outbound.stop_recording() {
            self.recorded = (!stopped.is_empty()).then(|| Arc::new(stopped.freeze()));
        }
    }

    /// Stops translation once the recording is full.
    pub(super) fn check_recording_full(&mut self) {
        if self.outbound.recording().is_some_and(Recording::is_full) {
            self.report(ErrorCode::RecordingFull);
            self.switch_translation(false);
        }
    }

    /// Lends the stopped recording on `reply`.
    pub(super) fn take_recording(&mut self, reply: Reply<Result<Arc<RecordedAudio>, ErrorCode>>) {
        reply.send(self.recorded.clone().ok_or(ErrorCode::RecordingUnavailable));
    }

    /// Drops the stopped recording (one in progress goes on).
    pub(super) fn discard_recording(&mut self) {
        self.recorded = None;
    }

    /// Publishes where the recording stands, its duration in whole seconds
    /// while it grows.
    pub(super) fn publish_recording(&mut self) {
        let recording = match (self.outbound.recording(), self.recorded.as_ref()) {
            (Some(recording), _) => RecordingSnapshot {
                state: RecordingState::Recording,
                duration: Duration::from_secs(recording.duration().as_secs()),
            },
            (None, Some(recorded)) => RecordingSnapshot {
                state: RecordingState::Ready,
                duration: recorded.duration(),
            },
            (None, None) => RecordingSnapshot::default(),
        };
        if recording != self.snapshot.recording {
            self.snapshot.recording = recording;
            self.changed = true;
        }
    }
}
