//! Audio streams backed by memory, paced on the wall clock like devices.
//!
//! [`FileSource`] delivers silence at 48 kHz in real time until its
//! [`ReplayGate`] opens, then the recording, then silence for as long as it
//! is read; it tells the gate when the file's first sample was "captured".
//! [`FileSink`] plays at 48 kHz in real time from its first write and keeps
//! everything it was given, with the instants it ran dry.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::sink::{AudioSink, SinkFill};
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::stream_health::{StreamHealth, StreamState};

use crate::replay_gate::ReplayGate;
use crate::timeline::{Gap, Timeline};

/// Samples at 48 kHz elapsed since `start`.
fn samples_since(start: Instant) -> usize {
    let nanos = start.elapsed().as_nanos() * u128::from(INTERNAL_SAMPLE_RATE) / 1_000_000_000;
    usize::try_from(nanos).unwrap_or(usize::MAX)
}

/// Plays a recording as if captured live, between silences.
pub struct FileSource {
    samples: Arc<[f32]>,
    gate: ReplayGate,
    start: Instant,
    delivered: usize,
    /// Samples delivered before the gate opened (where the file starts).
    file_start: Option<usize>,
}

impl FileSource {
    /// Starts "capturing" now: silence until `gate` opens, then `samples`
    /// (mono, 48 kHz).
    pub fn new(samples: Arc<[f32]>, gate: ReplayGate) -> Self {
        Self {
            samples,
            gate,
            start: Instant::now(),
            delivered: 0,
            file_start: None,
        }
    }
}

impl std::fmt::Debug for FileSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Lengths only: never the audio.
        f.debug_struct("FileSource")
            .field("samples", &self.samples.len())
            .field("gate_open", &self.gate.is_open())
            .field("delivered", &self.delivered)
            .field("file_start", &self.file_start)
            .finish()
    }
}

impl AudioSource for FileSource {
    fn read(&mut self, out: &mut [f32]) -> usize {
        let count = out.len().min(self.available());
        if self.file_start.is_none() && self.gate.is_open() {
            self.file_start = Some(self.delivered);
            let nanos = self.delivered as u128 * 1_000_000_000 / u128::from(INTERNAL_SAMPLE_RATE);
            let offset = Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX));
            self.gate.mark_started(self.start + offset);
        }
        for (index, slot) in out[..count].iter_mut().enumerate() {
            *slot = self
                .file_start
                .and_then(|first| self.samples.get(self.delivered + index - first))
                .copied()
                .unwrap_or(0.0);
        }
        self.delivered += count;
        count
    }

    fn available(&self) -> usize {
        samples_since(self.start).saturating_sub(self.delivered)
    }

    fn set_notify(&mut self, _notify: Notify) {
        // The engine polls every 10 ms; no wake-up needed.
    }

    fn health(&self) -> StreamHealth {
        StreamHealth {
            state: StreamState::Running,
            glitched_samples: 0,
        }
    }
}

#[derive(Default)]
struct SinkState {
    recorded: Vec<f32>,
    start: Option<Instant>,
    underrun: u64,
    /// Where the device ran dry (positions only).
    gaps: Vec<Gap>,
}

impl std::fmt::Debug for SinkState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Lengths only: never the audio.
        f.debug_struct("SinkState")
            .field("recorded", &self.recorded.len())
            .field("started", &self.start.is_some())
            .field("underrun", &self.underrun)
            .field("gaps", &self.gaps.len())
            .finish()
    }
}

/// Everything a [`FileSink`] was given, readable after the run.
#[derive(Clone, Default)]
pub struct Recording(Arc<Mutex<SinkState>>);

impl std::fmt::Debug for Recording {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Recording").field(&*self.lock()).finish()
    }
}

impl Recording {
    /// Samples written so far.
    pub fn samples(&self) -> Vec<f32> {
        self.lock().recorded.clone()
    }

    /// Samples the simulated device had to play as silence.
    pub fn underrun(&self) -> u64 {
        self.lock().underrun
    }

    /// When each recorded sample was heard, once the sink started.
    pub fn timeline(&self) -> Option<Timeline> {
        let state = self.lock();
        state
            .start
            .map(|start| Timeline::new(start, state.gaps.clone()))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SinkState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A playback device consuming 48 kHz in real time, recording its input.
pub struct FileSink {
    recording: Recording,
    capacity: usize,
}

impl std::fmt::Debug for FileSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileSink")
            .field("recording", &self.recording)
            .field("capacity", &self.capacity)
            .finish()
    }
}

impl FileSink {
    /// A sink holding up to `capacity` queued samples, recording into
    /// `recording`.
    pub fn new(recording: Recording, capacity: usize) -> Self {
        Self {
            recording,
            capacity,
        }
    }

    fn queued(state: &mut SinkState) -> usize {
        let Some(start) = state.start else {
            return 0;
        };
        let played = samples_since(start);
        let written = state.recorded.len() + usize::try_from(state.underrun).unwrap_or(usize::MAX);
        if played > written {
            // The device ran dry: it played silence meanwhile.
            let silence = (played - written) as u64;
            state.underrun += silence;
            let at = state.recorded.len();
            state.gaps.push(Gap {
                at,
                samples: silence,
            });
            return 0;
        }
        written - played
    }
}

impl AudioSink for FileSink {
    fn write(&mut self, samples: &[f32]) -> usize {
        let mut state = self.recording.lock();
        state.start.get_or_insert_with(Instant::now);
        let room = self.capacity.saturating_sub(Self::queued(&mut state));
        let accepted = samples.len().min(room);
        state.recorded.extend_from_slice(&samples[..accepted]);
        accepted
    }

    fn fill(&self) -> SinkFill {
        let mut state = self.recording.lock();
        SinkFill {
            queued: Self::queued(&mut state),
            capacity: self.capacity,
        }
    }

    fn health(&self) -> StreamHealth {
        StreamHealth {
            state: StreamState::Running,
            glitched_samples: self.recording.lock().underrun,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_gate() -> ReplayGate {
        let gate = ReplayGate::new();
        gate.open();
        gate
    }

    #[test]
    fn source_delivers_the_file_then_silence() {
        let mut source = FileSource::new(Arc::from(vec![0.5_f32; 4]), open_gate());
        source.start = Instant::now() - std::time::Duration::from_millis(1);
        let mut out = [1.0_f32; 8];
        assert_eq!(source.read(&mut out), 8);
        assert_eq!(out, [0.5, 0.5, 0.5, 0.5, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn replay_waits_for_the_gate() {
        let gate = ReplayGate::new();
        let mut source = FileSource::new(Arc::from(vec![0.5_f32; 4]), gate.clone());
        source.start = Instant::now() - std::time::Duration::from_millis(1);
        let mut out = [1.0_f32; 8];
        assert_eq!(source.read(&mut out), 8, "real-time pace while closed");
        assert_eq!(out, [0.0; 8], "silence while closed");
        gate.open();
        let mut out = [1.0_f32; 6];
        assert_eq!(source.read(&mut out), 6);
        assert_eq!(out, [0.5, 0.5, 0.5, 0.5, 0.0, 0.0], "file from its start");
    }

    #[test]
    fn source_tells_when_the_file_started() {
        let gate = ReplayGate::new();
        let mut source = FileSource::new(Arc::from(vec![0.5_f32; 4]), gate.clone());
        source.start = Instant::now() - Duration::from_millis(10);
        let mut out = [0.0_f32; 480];
        assert_eq!(source.read(&mut out), 480);
        assert_eq!(gate.started_at(), None, "not before the gate opens");
        gate.open();
        source.read(&mut out[..4]);
        // The file starts after the 480 samples (10 ms) of silence.
        assert_eq!(
            gate.started_at(),
            Some(source.start + Duration::from_millis(10))
        );
    }

    #[test]
    fn sink_keeps_where_it_ran_dry() {
        let recording = Recording::default();
        assert_eq!(recording.timeline(), None);
        let mut sink = FileSink::new(recording.clone(), 48_000);
        sink.write(&[0.1; 10]);
        std::thread::sleep(Duration::from_millis(20));
        sink.write(&[0.2; 10]);
        let state = recording.lock();
        assert_eq!(state.gaps.len(), 1);
        assert_eq!(state.gaps[0].at, 10);
        assert_eq!(state.gaps[0].samples, state.underrun);
        drop(state);
        let timeline = recording.timeline().expect("started");
        let start = recording.lock().start.expect("started");
        // Sample 10 was heard after the silence the device played.
        assert!(timeline.seconds_from(start, 10) >= 0.02);
    }

    #[test]
    fn debug_shows_no_samples() {
        let source = FileSource::new(Arc::from(vec![0.123_f32; 4]), ReplayGate::new());
        let recording = Recording::default();
        let mut sink = FileSink::new(recording.clone(), 10);
        sink.write(&[0.456; 4]);
        for text in [
            format!("{source:?}"),
            format!("{recording:?}"),
            format!("{sink:?}"),
        ] {
            assert!(!text.contains("0.123") && !text.contains("0.456"), "{text}");
        }
    }

    #[test]
    fn sink_records_and_respects_capacity() {
        let recording = Recording::default();
        // One second of room: the wall clock drains it in real time, so the
        // bounds leave half a second for a slow test machine.
        let capacity = 48_000;
        let mut sink = FileSink::new(recording.clone(), capacity);
        assert_eq!(sink.write(&vec![0.1; capacity]), capacity);
        let extra = sink.write(&vec![0.2; capacity]);
        assert!(extra < capacity / 2, "{extra}");
        assert_eq!(recording.samples().len(), capacity + extra);
        assert!(sink.fill().queued <= capacity);
    }
}
