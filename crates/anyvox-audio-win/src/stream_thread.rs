//! The system thread that owns one stream: started with an opening
//! handshake, stopped and joined when dropped.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyvox_core::error::ErrorCode;

use crate::detached::{self, FinishedFlag};
use crate::priority::AudioThread;

/// How long the owner waits for the device to open.
const OPEN_TIMEOUT: Duration = Duration::from_secs(5);

/// Step used while sleeping, so a stop request is seen quickly.
const PAUSE_STEP: Duration = Duration::from_millis(20);

/// Channel through which the thread reports whether the first opening worked.
pub(crate) type OpenReply = SyncSender<Result<(), ErrorCode>>;

/// Owner side of a stream thread.
pub(crate) struct StreamThread {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl StreamThread {
    /// Spawns `body` on a named thread and waits until it reports the result
    /// of its first opening. On failure the thread is gone when this returns
    /// an error (or, after a timeout, told to stop and left to finish).
    ///
    /// `key` names the endpoint and the kind of stream: while a thread of the
    /// same key left behind by a timeout is still running (and not deemed
    /// abandoned), no new one is started, so two openings never race.
    pub(crate) fn start(
        name: &str,
        key: &str,
        body: impl FnOnce(&AtomicBool, OpenReply) + Send + 'static,
    ) -> Result<Self, ErrorCode> {
        if !detached::wait_until_free(key, OPEN_TIMEOUT) {
            return Err(ErrorCode::DeviceUnavailable);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (reply, opened) = mpsc::sync_channel(1);
        let flag = Arc::clone(&stop);
        let (finished_flag, finished) = FinishedFlag::new();
        let handle = thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _finished = finished_flag;
                let _priority = AudioThread::enter();
                body(&flag, reply);
            })
            .map_err(|_| ErrorCode::Internal)?;
        match opened.recv_timeout(OPEN_TIMEOUT) {
            Ok(Ok(())) => Ok(Self {
                stop,
                handle: Some(handle),
            }),
            Ok(Err(code)) => {
                let _ = handle.join();
                Err(code)
            }
            Err(RecvTimeoutError::Timeout) => {
                stop.store(true, Ordering::Release);
                detached::leave(key, finished);
                Err(ErrorCode::DeviceUnavailable)
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = handle.join();
                Err(ErrorCode::Internal)
            }
        }
    }
}

impl Drop for StreamThread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl fmt::Debug for StreamThread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamThread")
            .field("stopping", &self.stop.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

/// Whether the owner asked the thread to stop.
pub(crate) fn stop_requested(stop: &AtomicBool) -> bool {
    stop.load(Ordering::Acquire)
}

/// Sleeps for `duration` unless a stop is requested first. Returns `false`
/// when the thread must stop.
pub(crate) fn pause(stop: &AtomicBool, duration: Duration) -> bool {
    let until = Instant::now() + duration;
    while !stop_requested(stop) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return true;
        }
        thread::sleep(left.min(PAUSE_STEP));
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_opening_failure_and_joins() {
        let result = StreamThread::start("test-fail", "test-fail", |_, reply| {
            let _ = reply.send(Err(ErrorCode::DeviceNotFound));
        });
        assert_eq!(result.err(), Some(ErrorCode::DeviceNotFound));
    }

    #[test]
    fn stops_when_dropped() {
        let thread = StreamThread::start("test-run", "test-run", |stop, reply| {
            let _ = reply.send(Ok(()));
            while pause(stop, Duration::from_secs(60)) {}
        })
        .expect("thread starts");
        drop(thread);
    }

    #[test]
    fn no_new_opening_while_a_timed_out_one_runs() {
        let slow = OPEN_TIMEOUT + Duration::from_millis(500);
        let started = Instant::now();
        let result = StreamThread::start("test-slow", "test-slow", move |_, reply| {
            thread::sleep(slow);
            let _ = reply.send(Ok(()));
        });
        assert_eq!(result.err(), Some(ErrorCode::DeviceUnavailable));
        // The next start on the same key waits for the left-behind thread.
        let thread = StreamThread::start("test-slow", "test-slow", |_, reply| {
            let _ = reply.send(Ok(()));
        })
        .expect("starts once the previous thread is done");
        assert!(started.elapsed() >= slow);
        drop(thread);
    }

    #[test]
    fn a_thread_that_quits_silently_is_an_internal_error() {
        let result = StreamThread::start("test-quit", "test-quit", |_, _| {});
        assert_eq!(result.err(), Some(ErrorCode::Internal));
    }
}
