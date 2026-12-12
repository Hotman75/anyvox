//! Capture from a fixed endpoint ([`AudioSource`]).

mod stream;

use std::fmt;
use std::sync::{Arc, Mutex};

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::audio::ring::{RingConsumer, sample_ring};
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::stream_health::StreamHealth;

use crate::health::SharedHealth;
use crate::stream_thread::StreamThread;

/// Captured audio buffered for the core: 200 ms.
const RING_SAMPLES: usize = INTERNAL_SAMPLE_RATE as usize / 5;

/// State shared with the capture thread.
#[derive(Debug, Default)]
pub(crate) struct CaptureShared {
    pub(crate) health: SharedHealth,
    /// Replaced by the owner; the audio thread only tries the lock and skips
    /// a wake-up rather than wait.
    pub(crate) notify: Mutex<Option<Notify>>,
}

/// Records one endpoint on its own thread, as mono `f32` at 48 kHz.
///
/// Samples that do not fit in the buffer (the core reading too slowly) are
/// dropped and counted in [`StreamHealth::glitched_samples`]. A lost endpoint
/// is reopened by identifier while the health reads `Recovering`.
pub struct EndpointCapture {
    consumer: RingConsumer,
    shared: Arc<CaptureShared>,
    _thread: StreamThread,
}

impl EndpointCapture {
    /// Opens endpoint `id` and starts capturing. Fails if the endpoint cannot
    /// be opened at all.
    pub fn open(id: &DeviceId) -> Result<Self, ErrorCode> {
        let (producer, consumer) = sample_ring(RING_SAMPLES);
        let shared = Arc::new(CaptureShared::default());
        let worker_shared = Arc::clone(&shared);
        let id = id.as_str().to_owned();
        let key = format!("capture:{id}");
        let thread = StreamThread::start("anyvox-capture", &key, move |stop, reply| {
            stream::run(&id, producer, &worker_shared, stop, reply);
        })?;
        Ok(Self {
            consumer,
            shared,
            _thread: thread,
        })
    }
}

impl AudioSource for EndpointCapture {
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

impl fmt::Debug for EndpointCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EndpointCapture")
            .field("available", &self.consumer.len())
            .field("health", &self.shared.health.snapshot())
            .finish_non_exhaustive()
    }
}
