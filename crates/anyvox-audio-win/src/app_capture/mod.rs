//! Capture of one application ([`AudioSource`]) through WASAPI process
//! loopback, attached again when the application restarts.

mod lifecycle;
mod silence;
mod status;
mod stream;

use std::fmt;
use std::sync::Arc;

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::audio::ring::{RingConsumer, sample_ring};
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::stream_health::StreamHealth;

pub use status::AppCaptureStatus;

use crate::stream_thread::StreamThread;
use status::AppCaptureShared;

/// Channels requested from the engine. A process loopback client has no mix
/// format of its own (J0-8): stereo is asked for, the engine converts, and
/// the frames are mixed down to mono at the edge.
pub(crate) const APP_CHANNELS: usize = 2;

/// Engine buffer requested for an application capture: 50 ms, in 100 ns
/// units.
pub(crate) const ENGINE_BUFFER_HNS: i64 = 500_000;

/// Captured audio buffered for the core: 200 ms.
const RING_SAMPLES: usize = INTERNAL_SAMPLE_RATE as usize / 5;

/// Records one application, with every process it starts, on its own
/// thread, as mono `f32` at 48 kHz.
///
/// The capture follows the application's own volume in the mixer. When the
/// application closes, the capture waits for it (health `Recovering`,
/// [`AppCaptureStatus::attached`] false) and attaches again when a process
/// of the same executable plays again. Samples that do not fit in the
/// buffer are dropped and counted in [`StreamHealth::glitched_samples`].
pub struct AppCapture {
    consumer: RingConsumer,
    shared: Arc<AppCaptureShared>,
    _thread: StreamThread,
}

impl AppCapture {
    /// Starts capturing `app`. Fails with [`ErrorCode::AppNotFound`] if it
    /// has no audio session now.
    pub(crate) fn open(app: &AppId) -> Result<Self, ErrorCode> {
        let (producer, consumer) = sample_ring(RING_SAMPLES);
        let shared = Arc::new(AppCaptureShared::default());
        let worker_shared = Arc::clone(&shared);
        let app = app.clone();
        let key = format!("app-capture:{app}");
        let thread = StreamThread::start("anyvox-app-capture", &key, move |stop, reply| {
            lifecycle::run(&app, producer, &worker_shared, stop, reply);
        })?;
        Ok(Self {
            consumer,
            shared,
            _thread: thread,
        })
    }

    /// Whether the application is attached, and whether it is silent.
    pub fn status(&self) -> AppCaptureStatus {
        self.shared.status()
    }
}

impl AudioSource for AppCapture {
    fn read(&mut self, out: &mut [f32]) -> usize {
        self.consumer.pop(out)
    }

    fn available(&self) -> usize {
        self.consumer.len()
    }

    fn set_notify(&mut self, notify: Notify) {
        if let Ok(mut slot) = self.shared.notify.lock() {
            *slot = Some(notify);
        }
    }

    fn health(&self) -> StreamHealth {
        self.shared.health.snapshot()
    }
}

impl fmt::Debug for AppCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppCapture")
            .field("available", &self.consumer.len())
            .field("status", &self.shared.status())
            .field("health", &self.shared.health.snapshot())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{SAMPLE_BYTES, decode_to_mono};

    #[test]
    fn engine_buffer_is_50_ms() {
        assert_eq!(ENGINE_BUFFER_HNS, 50 * 10_000);
    }

    #[test]
    fn stereo_packets_mix_down_to_mono() {
        // Left only, right only, both, opposite phases.
        let frames = [0.8_f32, 0.0, 0.0, 0.4, 0.5, 0.5, 0.3, -0.3];
        let bytes: Vec<u8> = frames.iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(bytes.len(), frames.len() * SAMPLE_BYTES);
        let mut scratch = [0.0; 8];
        let mut mono = [0.0; 4];
        let written = decode_to_mono(&bytes, APP_CHANNELS, &mut scratch, &mut mono);
        assert_eq!(written, 4);
        assert_eq!(mono, [0.4, 0.2, 0.5, 0.0]);
    }
}
