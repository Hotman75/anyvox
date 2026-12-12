//! Life cycle of a stream on its thread: open, run, and reopen the same
//! endpoint after a loss, with growing waits, until the owner stops it or the
//! endpoint is given up.

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::stream_health::StreamState;

use crate::com::join_mta;
use crate::health::SharedHealth;
use crate::retry::{RETRY_POLICY, Recovery, RetryPolicy};
use crate::stream_thread::{OpenReply, pause, stop_requested};

/// Why a running stream returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunEnd {
    /// The owner asked to stop.
    Stopped,
    /// The endpoint failed or went silent; it is reopened.
    Lost,
}

/// Opens the stream with `open` and drives it with `run`.
///
/// The result of the first opening goes to `reply`: a failure there ends the
/// thread. Later failures put the stream in [`StreamState::Recovering`] and
/// the same endpoint is reopened after growing waits ([`RETRY_POLICY`]); when
/// the policy gives up, the stream ends in [`StreamState::Failed`] with the
/// last error.
pub(crate) fn supervise<S>(
    stop: &AtomicBool,
    reply: OpenReply,
    health: &SharedHealth,
    open: impl FnMut() -> Result<S, ErrorCode>,
    run: impl FnMut(S) -> RunEnd,
) {
    supervise_with(RETRY_POLICY, stop, reply, health, open, run);
}

fn supervise_with<S>(
    policy: RetryPolicy,
    stop: &AtomicBool,
    reply: OpenReply,
    health: &SharedHealth,
    mut open: impl FnMut() -> Result<S, ErrorCode>,
    mut run: impl FnMut(S) -> RunEnd,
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
    let mut recovery = Recovery::new(policy);
    while !stop_requested(stop) {
        let code = match open() {
            Ok(stream) => {
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Ok(()));
                }
                let started = Instant::now();
                if run(stream) == RunEnd::Stopped {
                    return;
                }
                if started.elapsed() >= policy.stable_run {
                    recovery.reset();
                }
                ErrorCode::DeviceLost
            }
            Err(code) => {
                if let Some(reply) = reply.take() {
                    let _ = reply.send(Err(code));
                    return;
                }
                code
            }
        };
        let Some(wait) = recovery.failed() else {
            health.set(StreamState::Failed(code));
            return;
        };
        health.set(StreamState::Recovering);
        if !pause(stop, wait) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    fn quick(max_attempts: u32) -> RetryPolicy {
        RetryPolicy {
            first_delay: Duration::from_millis(1),
            max_delay: Duration::from_millis(4),
            max_attempts,
            deadline: Duration::from_secs(60),
            stable_run: Duration::from_secs(60),
        }
    }

    #[test]
    fn gives_up_after_repeated_failures_with_the_last_error() {
        let stop = AtomicBool::new(false);
        let health = SharedHealth::default();
        let (reply, opened) = mpsc::sync_channel(1);
        let mut opens = 0;
        supervise_with(
            quick(3),
            &stop,
            reply,
            &health,
            || {
                opens += 1;
                if opens == 1 {
                    Ok(())
                } else {
                    Err(ErrorCode::DeviceNotFound)
                }
            },
            |()| RunEnd::Lost,
        );
        assert_eq!(opened.recv().unwrap(), Ok(()));
        // The loss, then two failed reopenings: three failures in a row.
        assert_eq!(opens, 3);
        assert_eq!(
            health.snapshot().state,
            StreamState::Failed(ErrorCode::DeviceNotFound)
        );
    }

    #[test]
    fn a_stream_lost_right_after_opening_also_gives_up() {
        let stop = AtomicBool::new(false);
        let health = SharedHealth::default();
        let (reply, _opened) = mpsc::sync_channel(1);
        let mut runs = 0;
        supervise_with(
            quick(4),
            &stop,
            reply,
            &health,
            || Ok(()),
            |()| {
                runs += 1;
                RunEnd::Lost
            },
        );
        assert_eq!(runs, 4);
        assert_eq!(
            health.snapshot().state,
            StreamState::Failed(ErrorCode::DeviceLost)
        );
    }

    #[test]
    fn a_first_failure_is_reported_and_ends_the_thread() {
        let stop = AtomicBool::new(false);
        let health = SharedHealth::default();
        let (reply, opened) = mpsc::sync_channel(1);
        supervise_with(
            quick(3),
            &stop,
            reply,
            &health,
            || Err::<(), _>(ErrorCode::DeviceUnavailable),
            |()| RunEnd::Stopped,
        );
        assert_eq!(opened.recv().unwrap(), Err(ErrorCode::DeviceUnavailable));
        assert_eq!(health.snapshot().state, StreamState::Starting);
    }

    #[test]
    fn recovers_while_the_endpoint_comes_back() {
        let stop = AtomicBool::new(false);
        let health = SharedHealth::default();
        let (reply, _opened) = mpsc::sync_channel(1);
        let mut opens = 0;
        supervise_with(
            quick(3),
            &stop,
            reply,
            &health,
            || {
                opens += 1;
                // Open, lost, one failed reopening, then back for good.
                if opens == 2 {
                    Err(ErrorCode::DeviceNotFound)
                } else {
                    Ok(opens)
                }
            },
            |n| {
                if n >= 3 {
                    RunEnd::Stopped
                } else {
                    RunEnd::Lost
                }
            },
        );
        assert_eq!(opens, 3);
        assert_eq!(health.snapshot().state, StreamState::Recovering);
    }
}
