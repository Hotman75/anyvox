//! Audio source fed by the test.

use std::collections::VecDeque;

use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::stream_health::{StreamHealth, StreamState};

use crate::shared::Shared;

#[derive(Debug)]
struct State {
    buffer: VecDeque<f32>,
    capacity: Option<usize>,
    health: StreamHealth,
    notify: Option<Notify>,
}

/// [`AudioSource`] whose samples are pushed by the test through a
/// [`FakeSourceHandle`].
#[derive(Debug)]
pub struct FakeSource {
    shared: Shared<State>,
}

/// Test-side control of a [`FakeSource`].
#[derive(Clone, Debug)]
pub struct FakeSourceHandle {
    shared: Shared<State>,
}

impl FakeSource {
    /// A source with an unbounded buffer.
    pub fn new() -> (Self, FakeSourceHandle) {
        Self::build(None)
    }

    /// A source whose buffer holds `capacity` samples; pushing more drops the
    /// oldest and counts them in [`StreamHealth::glitched_samples`].
    pub fn with_capacity(capacity: usize) -> (Self, FakeSourceHandle) {
        Self::build(Some(capacity))
    }

    fn build(capacity: Option<usize>) -> (Self, FakeSourceHandle) {
        let shared = Shared::new(State {
            buffer: VecDeque::new(),
            capacity,
            health: StreamHealth::default(),
            notify: None,
        });
        (
            Self {
                shared: shared.clone(),
            },
            FakeSourceHandle { shared },
        )
    }
}

impl AudioSource for FakeSource {
    fn read(&mut self, out: &mut [f32]) -> usize {
        let mut state = self.shared.lock();
        let count = out.len().min(state.buffer.len());
        for (slot, sample) in out.iter_mut().zip(state.buffer.drain(..count)) {
            *slot = sample;
        }
        count
    }

    fn available(&self) -> usize {
        self.shared.lock().buffer.len()
    }

    fn set_notify(&mut self, notify: Notify) {
        self.shared.lock().notify = Some(notify);
    }

    fn health(&self) -> StreamHealth {
        self.shared.lock().health
    }
}

impl FakeSourceHandle {
    /// Buffers `samples` as if just captured, marks the stream running and
    /// invokes the registered callback.
    pub fn push(&self, samples: &[f32]) {
        let notify = {
            let mut state = self.shared.lock();
            state.buffer.extend(samples.iter().copied());
            if let Some(capacity) = state.capacity {
                let excess = state.buffer.len().saturating_sub(capacity);
                state.buffer.drain(..excess);
                state.health.glitched_samples += excess as u64;
            }
            if state.health.state == StreamState::Starting {
                state.health.state = StreamState::Running;
            }
            state.notify.clone()
        };
        if let Some(notify) = notify {
            notify.notify();
        }
    }

    /// Samples buffered and not yet read.
    pub fn pending(&self) -> usize {
        self.shared.lock().buffer.len()
    }

    /// Forces the stream state (for example `Failed(DeviceLost)`).
    pub fn set_state(&self, state: StreamState) {
        self.shared.lock().health.state = state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn reads_what_was_pushed_without_blocking() {
        let (mut source, handle) = FakeSource::new();
        let mut out = [9.0; 4];
        assert_eq!(source.read(&mut out), 0);
        assert_eq!(source.health().state, StreamState::Starting);

        handle.push(&[0.1, 0.2, 0.3]);
        assert_eq!(source.available(), 3);
        assert_eq!(source.read(&mut out), 3);
        assert_eq!(&out[..3], &[0.1, 0.2, 0.3]);
        assert_eq!(source.health().state, StreamState::Running);
        assert_eq!(handle.pending(), 0);
    }

    #[test]
    fn overflow_drops_oldest_and_counts() {
        let (mut source, handle) = FakeSource::with_capacity(2);
        handle.push(&[1.0, 2.0, 3.0]);
        let mut out = [0.0; 2];
        assert_eq!(source.read(&mut out), 2);
        assert_eq!(out, [2.0, 3.0]);
        assert_eq!(source.health().glitched_samples, 1);
    }

    #[test]
    fn push_notifies() {
        let (mut source, handle) = FakeSource::new();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&count);
        source.set_notify(Notify::new(move || {
            seen.fetch_add(1, Ordering::Relaxed);
        }));
        handle.push(&[0.0]);
        assert_eq!(count.load(Ordering::Relaxed), 1);
    }
}
