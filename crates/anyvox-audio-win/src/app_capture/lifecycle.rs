//! Life cycle of an application capture on its thread: find the process,
//! capture it, and attach again when the application restarts.
//!
//! Unlike an endpoint, an application may be closed for a long time: while
//! it has no audio session the capture waits for it indefinitely, in
//! [`StreamState::Recovering`], without counting it as a failure. Only real
//! capture failures go through [`RETRY_POLICY`] and may end in
//! [`StreamState::Failed`].

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use anyvox_core::audio::ring::RingProducer;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::stream_health::StreamState;

use super::silence::SilenceTracker;
use super::status::AppCaptureShared;
use super::stream::{AppStream, AttachEnd};
use crate::apps::find_target;
use crate::com::join_mta;
use crate::retry::{RETRY_POLICY, Recovery};
use crate::stream_thread::{OpenReply, pause, stop_requested};

/// Wait between two looks for an application that is not there.
const ABSENT_POLL: Duration = Duration::from_millis(500);

/// Entry point of the capture thread. The first attachment's result goes to
/// `reply`: a failure there ends the thread.
pub(super) fn run(
    app: &AppId,
    mut producer: RingProducer,
    shared: &AppCaptureShared,
    stop: &AtomicBool,
    reply: OpenReply,
) {
    // Created first, dropped last: every stream is gone before the thread
    // leaves the MTA.
    let _com = match join_mta() {
        Ok(guard) => guard,
        Err(code) => {
            let _ = reply.send(Err(code));
            return;
        }
    };
    let mut reply = Some(reply);
    let mut recovery = Recovery::new(RETRY_POLICY);
    let mut silence = SilenceTracker::new();
    let mut attached_before = false;
    while !stop_requested(stop) {
        let code = match find_target(app).and_then(|pid| AppStream::open(app, pid)) {
            Ok(stream) => {
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Ok(()));
                }
                if attached_before {
                    shared.count_reattachment();
                }
                attached_before = true;
                let started = Instant::now();
                let end = stream.run(&mut producer, shared, &mut silence, stop);
                detach(shared, &mut silence);
                match end {
                    AttachEnd::Stopped => return,
                    AttachEnd::ProcessEnded => {
                        // The application closed: not a failure.
                        recovery.reset();
                        shared.health.set(StreamState::Recovering);
                        continue;
                    }
                    AttachEnd::Lost => {
                        if started.elapsed() >= RETRY_POLICY.stable_run {
                            recovery.reset();
                        }
                        ErrorCode::DeviceLost
                    }
                }
            }
            Err(code) => {
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Err(code));
                    return;
                }
                if code == ErrorCode::AppNotFound {
                    shared.health.set(StreamState::Recovering);
                    if !pause(stop, ABSENT_POLL) {
                        return;
                    }
                    continue;
                }
                code
            }
        };
        let Some(wait) = recovery.failed() else {
            shared.health.set(StreamState::Failed(code));
            shared.wake();
            return;
        };
        shared.health.set(StreamState::Recovering);
        if !pause(stop, wait) {
            return;
        }
    }
}

/// Marks the capture detached and silent, and tells the owner.
fn detach(shared: &AppCaptureShared, silence: &mut SilenceTracker) {
    shared.set_attached(false);
    silence.reset();
    shared.set_silent(true);
    shared.wake();
}
