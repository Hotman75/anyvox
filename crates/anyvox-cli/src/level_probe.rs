//! Reads, on its own thread, the level of an application in the system
//! volume mixer every few tens of milliseconds, through its own access to
//! the mixer (not the engine's): what the user would see in the mixer
//! while the "listen" mode lowers and restores it. Only levels come out.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::app_volume::AppVolume;

/// Wait between two readings.
const STEP: Duration = Duration::from_millis(50);

/// One reading: when, and the loudest session's level (`None` when the
/// application had no audio session or the mixer refused).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelSample {
    /// When it was read.
    pub at: Instant,
    /// Loudest level, `0.0` to `1.0`.
    pub level: Option<f32>,
}

/// The loudest level of `app` now, through `volume`.
pub fn read_level(volume: &dyn AppVolume, app: &AppId) -> Option<f32> {
    volume
        .read(app)
        .ok()
        .flatten()
        .map(|levels| levels.loudest())
}

/// A running probe.
pub struct LevelProbe {
    samples: Arc<Mutex<Vec<LevelSample>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for LevelProbe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LevelProbe")
            .field("samples", &self.lock().len())
            .finish_non_exhaustive()
    }
}

impl LevelProbe {
    /// Starts reading `app`'s level through `volume`.
    pub fn start(volume: Arc<dyn AppVolume>, app: AppId) -> Self {
        let samples = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let samples = Arc::clone(&samples);
            let stop = Arc::clone(&stop);
            thread::spawn(move || {
                while !stop.load(Ordering::Acquire) {
                    let sample = LevelSample {
                        at: Instant::now(),
                        level: read_level(volume.as_ref(), &app),
                    };
                    samples
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(sample);
                    thread::sleep(STEP);
                }
            })
        };
        Self {
            samples,
            stop,
            thread: Some(thread),
        }
    }

    /// The last reading, if any.
    pub fn latest(&self) -> Option<LevelSample> {
        self.lock().last().copied()
    }

    /// Stops reading and returns every reading.
    pub fn finish(mut self) -> Vec<LevelSample> {
        self.halt();
        std::mem::take(&mut *self.lock())
    }

    fn halt(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<LevelSample>> {
        self.samples.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for LevelProbe {
    fn drop(&mut self) {
        self.halt();
    }
}

#[cfg(test)]
mod tests {
    use anyvox_testkit::fake_app_volume::FakeAppVolume;

    use super::*;

    #[test]
    fn reads_the_level_until_stopped() {
        let volume = Arc::new(FakeAppVolume::new());
        let app = AppId::new("player");
        volume.set_level(&app, 0.8);
        let probe = LevelProbe::start(volume, app);
        thread::sleep(Duration::from_millis(120));
        assert_eq!(probe.latest().and_then(|s| s.level), Some(0.8));
        let samples = probe.finish();
        assert!(samples.len() >= 2, "{}", samples.len());
    }
}
