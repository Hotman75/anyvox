//! The recording of the "speak" mode to a file: kept in memory while the
//! mode translates, frozen when it stops, then lent to whoever writes it
//! (out of the 10 ms loop) until it is discarded. While it waits, a new
//! start is refused with [`ErrorCode::RecordingPending`]: nothing unsaved
//! is ever dropped without the user deleting it. When it reaches its bound,
//! translation stops with [`ErrorCode::RecordingFull`]. Translation still
//! on its way when the switch goes off is not kept. Every change is
//! published as [`EngineEvent::RecordingChanged`] (once a second at most
//! while it grows: its duration counts whole seconds).

use std::sync::Arc;
use std::time::Duration;

use crate::api::event::EngineEvent;
use crate::api::recording::{RecordingSnapshot, RecordingState};
use crate::api::reply::Reply;
use crate::engine::engine::Engine;
use crate::error::ErrorCode;
use crate::pipeline::recording::{RecordedAudio, Recording};

impl Engine {
    /// Starts a recording when the voice chain translates to memory,
    /// freezes it when it stops. A recording still kept is never replaced
    /// (the switch refuses to start over it).
    pub(super) fn sync_recording(&mut self) {
        let records = self.voice_to_memory() && self.outbound.is_active();
        let recording = self.outbound.recording().is_some();
        if records && !recording && self.recorded.is_none() {
            self.outbound.start_recording();
        } else if !records && let Some(stopped) = self.outbound.stop_recording() {
            self.recorded = (!stopped.is_empty()).then(|| Arc::new(stopped.freeze()));
        }
    }

    /// Whether switching translation on would record over the recording
    /// kept in memory.
    pub(super) fn recording_pending(&self) -> bool {
        self.recorded.is_some() && self.voice_to_memory()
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

    /// Drops the stopped recording if it is still `saved`.
    pub(super) fn discard_recording_if(&mut self, saved: &Arc<RecordedAudio>) {
        if self
            .recorded
            .as_ref()
            .is_some_and(|kept| Arc::ptr_eq(kept, saved))
        {
            self.recorded = None;
        }
    }

    /// Publishes where the recording stands, its duration in whole seconds
    /// while it grows.
    pub(super) fn publish_recording(&mut self) {
        let (state, duration) = match (self.outbound.recording(), self.recorded.as_ref()) {
            (Some(recording), _) => (
                RecordingState::Recording,
                Duration::from_secs(recording.duration().as_secs()),
            ),
            (None, Some(recorded)) => (RecordingState::Ready, recorded.duration()),
            (None, None) => (RecordingState::Empty, Duration::ZERO),
        };
        let recording = RecordingSnapshot {
            state,
            duration,
            saving: self.recording_saving,
        };
        if recording != self.snapshot.recording {
            self.snapshot.recording = recording;
            self.changed = true;
            self.events
                .push_back(EngineEvent::RecordingChanged(recording));
        }
    }
}
