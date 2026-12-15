//! Playback to a fixed endpoint ([`AudioSink`]).

mod open;
mod starvation;
mod stream;

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::audio::ring::{RingProducer, sample_ring};
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::sink::{AudioSink, SinkFill};
use anyvox_core::ports::stream_health::StreamHealth;

use crate::health::SharedHealth;
use crate::stream_thread::StreamThread;

/// Audio the core may queue ahead of the engine: 200 ms.
const RING_SAMPLES: usize = INTERNAL_SAMPLE_RATE as usize / 5;

/// State shared with the playback thread.
#[derive(Debug, Default)]
pub(crate) struct RenderShared {
    pub(crate) health: SharedHealth,
    /// Frames written to the engine and not yet played.
    pub(crate) engine_queued: AtomicUsize,
    /// Size of the engine buffer, in frames.
    pub(crate) engine_capacity: AtomicUsize,
}

/// Plays mono `f32` at 48 kHz to one endpoint from its own thread.
///
/// When the core leaves it dry, it plays silence, counted in
/// [`StreamHealth::glitched_samples`] once audio has started. A lost endpoint
/// is reopened by identifier while the health reads `Recovering`.
pub struct EndpointRender {
    producer: RingProducer,
    shared: Arc<RenderShared>,
    _thread: StreamThread,
}

impl EndpointRender {
    /// Opens endpoint `id` and starts playing. Fails if the endpoint cannot
    /// be opened at all.
    pub fn open(id: &DeviceId) -> Result<Self, ErrorCode> {
        let (producer, consumer) = sample_ring(RING_SAMPLES);
        let shared = Arc::new(RenderShared::default());
        let worker_shared = Arc::clone(&shared);
        let id = id.as_str().to_owned();
        let key = format!("render:{id}");
        let thread = StreamThread::start("anyvox-render", &key, move |stop, reply| {
            stream::run(&id, consumer, &worker_shared, stop, reply);
        })?;
        Ok(Self {
            producer,
            shared,
            _thread: thread,
        })
    }
}

impl AudioSink for EndpointRender {
    fn write(&mut self, samples: &[f32]) -> usize {
        let free = self.producer.free();
        let accepted = samples.len().min(free);
        self.producer.push(&samples[..accepted])
    }

    /// Queued audio covers this sink's buffer and the engine's.
    fn fill(&self) -> SinkFill {
        let engine_queued = self.shared.engine_queued.load(Ordering::Relaxed);
        let engine_capacity = self.shared.engine_capacity.load(Ordering::Relaxed);
        SinkFill {
            queued: self.producer.capacity() - self.producer.free() + engine_queued,
            capacity: self.producer.capacity() + engine_capacity,
        }
    }

    fn health(&self) -> StreamHealth {
        self.shared.health.snapshot()
    }
}

impl fmt::Debug for EndpointRender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EndpointRender")
            .field("fill", &self.fill())
            .field("health", &self.shared.health.snapshot())
            .finish_non_exhaustive()
    }
}
