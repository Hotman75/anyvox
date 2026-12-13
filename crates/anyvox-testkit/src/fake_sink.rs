//! Audio sink whose playback is driven by the test.

use std::collections::VecDeque;

use anyvox_core::ports::sink::{AudioSink, SinkFill};
use anyvox_core::ports::stream_health::{StreamHealth, StreamState};

use crate::shared::Shared;

/// What a [`FakeSink`] keeps of the audio it handles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Recording {
    /// Every written and played sample, plus counters and gaps.
    #[default]
    All,
    /// Counters and gaps only, for long runs; [`FakeSinkHandle::written`]
    /// and [`FakeSinkHandle::played`] stay empty.
    CountersOnly,
}

/// Run of silence played because the queue was empty (an underrun).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    /// Position of the first silent sample among all played samples.
    pub start: u64,
    /// Number of silent samples.
    pub len: u64,
}

#[derive(Debug)]
struct State {
    queue: VecDeque<f32>,
    capacity: usize,
    recording: Recording,
    written: Vec<f32>,
    played: Vec<f32>,
    written_count: u64,
    rejected_count: u64,
    played_count: u64,
    gaps: Vec<Gap>,
    health: StreamHealth,
}

/// [`AudioSink`] with a bounded queue; the test plays it out through a
/// [`FakeSinkHandle`].
#[derive(Debug)]
pub struct FakeSink {
    shared: Shared<State>,
}

/// Test-side control of a [`FakeSink`].
#[derive(Clone, Debug)]
pub struct FakeSinkHandle {
    shared: Shared<State>,
}

impl FakeSink {
    /// A sink that queues up to `capacity` samples and records everything.
    pub fn new(capacity: usize) -> (Self, FakeSinkHandle) {
        Self::with_recording(capacity, Recording::All)
    }

    /// A sink that queues up to `capacity` samples and keeps what `recording`
    /// says.
    pub fn with_recording(capacity: usize, recording: Recording) -> (Self, FakeSinkHandle) {
        let shared = Shared::new(State {
            queue: VecDeque::new(),
            capacity,
            recording,
            written: Vec::new(),
            played: Vec::new(),
            written_count: 0,
            rejected_count: 0,
            played_count: 0,
            gaps: Vec::new(),
            health: StreamHealth::default(),
        });
        (
            Self {
                shared: shared.clone(),
            },
            FakeSinkHandle { shared },
        )
    }
}

impl AudioSink for FakeSink {
    fn write(&mut self, samples: &[f32]) -> usize {
        let mut state = self.shared.lock();
        let room = state.capacity.saturating_sub(state.queue.len());
        let accepted = &samples[..samples.len().min(room)];
        state.queue.extend(accepted.iter().copied());
        state.written_count += accepted.len() as u64;
        state.rejected_count += (samples.len() - accepted.len()) as u64;
        if state.recording == Recording::All {
            state.written.extend_from_slice(accepted);
        }
        accepted.len()
    }

    fn fill(&self) -> SinkFill {
        let state = self.shared.lock();
        SinkFill {
            queued: state.queue.len(),
            capacity: state.capacity,
        }
    }

    fn health(&self) -> StreamHealth {
        self.shared.lock().health
    }
}

impl State {
    fn record_gap(&mut self, start: u64, len: u64) {
        if len == 0 {
            return;
        }
        match self.gaps.last_mut() {
            Some(last) if last.start + last.len == start => last.len += len,
            _ => self.gaps.push(Gap { start, len }),
        }
    }
}

impl FakeSinkHandle {
    /// Plays `count` samples as the device would: queued samples first, then
    /// silence counted in [`StreamHealth::glitched_samples`] and in
    /// [`FakeSinkHandle::gaps`].
    pub fn play(&self, count: usize) {
        let mut state = self.shared.lock();
        let available = count.min(state.queue.len());
        let missing = count - available;
        if state.recording == Recording::All {
            let played: Vec<f32> = state.queue.drain(..available).collect();
            state.played.extend(played);
            state.played.extend(std::iter::repeat_n(0.0, missing));
        } else {
            state.queue.drain(..available);
        }
        let gap_start = state.played_count + available as u64;
        state.record_gap(gap_start, missing as u64);
        state.played_count += count as u64;
        state.health.glitched_samples += missing as u64;
        if state.health.state == StreamState::Starting {
            state.health.state = StreamState::Running;
        }
    }

    /// Every sample accepted by [`AudioSink::write`] so far (empty with
    /// [`Recording::CountersOnly`]).
    pub fn written(&self) -> Vec<f32> {
        self.shared.lock().written.clone()
    }

    /// Every sample played so far, silence included (empty with
    /// [`Recording::CountersOnly`]).
    pub fn played(&self) -> Vec<f32> {
        self.shared.lock().played.clone()
    }

    /// The last `count` samples played (fewer if less was played; empty with
    /// [`Recording::CountersOnly`]).
    pub fn last_played(&self, count: usize) -> Vec<f32> {
        let state = self.shared.lock();
        let start = state.played.len().saturating_sub(count);
        state.played[start..].to_vec()
    }

    /// Number of samples accepted by [`AudioSink::write`] so far.
    pub fn written_count(&self) -> u64 {
        self.shared.lock().written_count
    }

    /// Number of samples refused by [`AudioSink::write`] so far, the queue
    /// being full (an overflow: that audio is lost).
    pub fn rejected_count(&self) -> u64 {
        self.shared.lock().rejected_count
    }

    /// Number of samples played so far, silence included.
    pub fn played_count(&self) -> u64 {
        self.shared.lock().played_count
    }

    /// Underruns, in order; adjacent ones are merged.
    pub fn gaps(&self) -> Vec<Gap> {
        self.shared.lock().gaps.clone()
    }

    /// Longest underrun, if any.
    pub fn longest_gap(&self) -> Option<Gap> {
        self.shared
            .lock()
            .gaps
            .iter()
            .copied()
            .max_by_key(|g| g.len)
    }

    /// Forces the stream state (for example `Failed(DeviceLost)`).
    pub fn set_state(&self, state: StreamState) {
        self.shared.lock().health.state = state;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_is_bounded_and_never_blocks() {
        let (mut sink, handle) = FakeSink::new(3);
        assert_eq!(sink.write(&[0.1, 0.2]), 2);
        assert_eq!(sink.write(&[0.3, 0.4]), 1);
        assert_eq!(
            sink.fill(),
            SinkFill {
                queued: 3,
                capacity: 3
            }
        );
        assert_eq!(handle.written(), vec![0.1, 0.2, 0.3]);
        assert_eq!(handle.written_count(), 3);
        assert_eq!(handle.rejected_count(), 1);
    }

    #[test]
    fn underrun_plays_silence_and_counts() {
        let (mut sink, handle) = FakeSink::new(10);
        sink.write(&[0.5, 0.5]);
        handle.play(5);
        assert_eq!(handle.played(), vec![0.5, 0.5, 0.0, 0.0, 0.0]);
        assert_eq!(sink.health().glitched_samples, 3);
        assert_eq!(sink.health().state, StreamState::Running);
        assert_eq!(sink.fill().queued, 0);
        assert_eq!(handle.gaps(), vec![Gap { start: 2, len: 3 }]);
    }

    #[test]
    fn last_played_is_the_tail() {
        let (mut sink, handle) = FakeSink::new(10);
        sink.write(&[0.1, 0.2, 0.3]);
        handle.play(4);
        assert_eq!(handle.last_played(2), vec![0.3, 0.0]);
        assert_eq!(handle.last_played(9), vec![0.1, 0.2, 0.3, 0.0]);
    }

    #[test]
    fn counters_only_keeps_no_samples_but_tracks_gaps() {
        let (mut sink, handle) = FakeSink::with_recording(100, Recording::CountersOnly);
        sink.write(&[0.1; 4]);
        handle.play(6); // gap at 4, len 2
        handle.play(3); // contiguous: merged, len 5
        sink.write(&[0.1; 2]);
        handle.play(3); // gap at 11, len 1
        assert!(handle.written().is_empty());
        assert!(handle.played().is_empty());
        assert_eq!(handle.written_count(), 6);
        assert_eq!(handle.played_count(), 12);
        assert_eq!(
            handle.gaps(),
            vec![Gap { start: 4, len: 5 }, Gap { start: 11, len: 1 }]
        );
        assert_eq!(handle.longest_gap(), Some(Gap { start: 4, len: 5 }));
        assert_eq!(sink.health().glitched_samples, 6);
    }
}
