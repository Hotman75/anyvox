//! Stream threads left behind when their opening timed out.
//!
//! Such a thread may still be inside the system call that opens the
//! endpoint. A new stream on the same endpoint waits for it to finish, so two
//! openings never race, unless it has been stuck so long that it is deemed
//! abandoned.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// A thread still running after this long is deemed abandoned (stuck in the
/// system) and no longer holds up new openings of its endpoint.
const ABANDON_AFTER: Duration = Duration::from_secs(30);

/// Step between two checks while waiting for a thread to finish.
const POLL_STEP: Duration = Duration::from_millis(20);

/// Threads left behind, process-wide.
static LEFT: Mutex<Vec<Left>> = Mutex::new(Vec::new());

#[derive(Debug)]
struct Left {
    key: String,
    finished: Arc<AtomicBool>,
    since: Instant,
}

/// Set when the thread body returns (or unwinds): held by the thread.
#[derive(Debug)]
pub(crate) struct FinishedFlag(Arc<AtomicBool>);

impl FinishedFlag {
    pub(crate) fn new() -> (Self, Arc<AtomicBool>) {
        let finished = Arc::new(AtomicBool::new(false));
        (Self(Arc::clone(&finished)), finished)
    }
}

impl Drop for FinishedFlag {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Records a thread of endpoint `key` left running after a timeout.
pub(crate) fn leave(key: &str, finished: Arc<AtomicBool>) {
    if let Ok(mut left) = LEFT.lock() {
        left.push(Left {
            key: key.to_owned(),
            finished,
            since: Instant::now(),
        });
    }
}

/// Waits up to `timeout` until no live, non-abandoned thread of `key` is
/// left. Returns whether the endpoint is free.
pub(crate) fn wait_until_free(key: &str, timeout: Duration) -> bool {
    wait_until_free_with(key, timeout, ABANDON_AFTER)
}

fn wait_until_free_with(key: &str, timeout: Duration, abandon_after: Duration) -> bool {
    let until = Instant::now() + timeout;
    loop {
        if !busy(key, abandon_after) {
            return true;
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        thread::sleep(left.min(POLL_STEP));
    }
}

/// Forgets finished threads and the abandoned ones of `key`, then tells
/// whether one of `key` remains.
fn busy(key: &str, abandon_after: Duration) -> bool {
    let Ok(mut left) = LEFT.lock() else {
        return false;
    };
    left.retain(|thread| {
        !thread.finished.load(Ordering::Acquire)
            && (thread.key != key || thread.since.elapsed() < abandon_after)
    });
    left.iter().any(|thread| thread.key == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_thread_frees_its_endpoint() {
        let (flag, finished) = FinishedFlag::new();
        leave("test-detached-finish", finished);
        assert!(!wait_until_free("test-detached-finish", Duration::ZERO));
        assert!(wait_until_free("test-detached-other", Duration::ZERO));
        drop(flag);
        assert!(wait_until_free("test-detached-finish", Duration::ZERO));
    }

    #[test]
    fn waits_for_a_thread_finishing_soon() {
        let (flag, finished) = FinishedFlag::new();
        leave("test-detached-wait", finished);
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            drop(flag);
        });
        assert!(wait_until_free(
            "test-detached-wait",
            Duration::from_secs(5)
        ));
        worker.join().unwrap();
    }

    #[test]
    fn an_old_stuck_thread_is_abandoned() {
        let (_flag, finished) = FinishedFlag::new();
        leave("test-detached-stuck", finished);
        assert!(wait_until_free_with(
            "test-detached-stuck",
            Duration::ZERO,
            Duration::ZERO
        ));
    }
}
