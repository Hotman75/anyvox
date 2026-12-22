//! Samples the outbound playback backlog during a `run`, to tell whether
//! translated audio piles up locally (arrives faster than it is played) or
//! not.
//!
//! Reads the engine's published snapshot on a fixed cadence from its own
//! thread. Durations only: never audio nor text.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyvox_core::engine::handle::EngineHandle;

/// Interval between two samples.
const PERIOD: Duration = Duration::from_millis(100);

/// One sample: seconds since the probe started, backlog then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BacklogSample {
    /// Seconds since the probe started.
    pub at: f64,
    /// Translated audio waiting to be played.
    pub backlog: Duration,
}

/// Running probe; [`BacklogProbe::finish`] stops it and hands the samples.
/// Dropped without it (an error between start and finish), it stops too:
/// its thread never outlives the run.
pub struct BacklogProbe {
    stop: Arc<AtomicBool>,
    /// Taken by [`BacklogProbe::finish`].
    thread: Option<JoinHandle<Vec<BacklogSample>>>,
    /// Instant the samples are counted from.
    pub start: Instant,
}

impl BacklogProbe {
    /// Starts sampling `handle` now.
    pub fn start(handle: EngineHandle) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let start = Instant::now();
        let flag = Arc::clone(&stop);
        let thread = thread::spawn(move || {
            let mut samples = Vec::new();
            while !flag.load(Ordering::Relaxed) {
                let backlog = handle.snapshot().outbound.playback_backlog;
                samples.push(BacklogSample {
                    at: start.elapsed().as_secs_f64(),
                    backlog,
                });
                thread::sleep(PERIOD);
            }
            samples
        });
        Self {
            stop,
            thread: Some(thread),
            start,
        }
    }

    /// Stops sampling; the samples taken.
    pub fn finish(mut self) -> Vec<BacklogSample> {
        self.stop.store(true, Ordering::Relaxed);
        self.thread
            .take()
            .and_then(|thread| thread.join().ok())
            .unwrap_or_default()
    }
}

impl Drop for BacklogProbe {
    /// Raises the stop flag; the thread ends at its next sample, unwaited.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_the_probe_raises_its_stop() {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let probe = BacklogProbe {
            stop,
            thread: Some(thread::spawn(move || {
                while !flag.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(1));
                }
                Vec::new()
            })),
            start: Instant::now(),
        };
        let stopped = Arc::clone(&probe.stop);
        drop(probe);
        assert!(stopped.load(Ordering::Relaxed));
    }
}
