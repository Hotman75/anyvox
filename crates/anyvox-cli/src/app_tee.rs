//! A real application catalog whose captures keep, in memory, what the
//! engine read from them, placed on the wall clock: the "spoken" side of
//! the measurements when the other party (or the listened video) is a real
//! process. Only positions and levels come out of it, never the audio.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioCatalog, AppAudioInfo, AppId};
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::source::AudioSource;
use anyvox_core::ports::stream_health::StreamHealth;

use crate::timeline::{Gap, Timeline};

/// Delivery shortfall tolerated before a gap is assumed (the capture holds
/// up to 200 ms and is read every 10 ms).
const GAP_TOLERANCE: usize = INTERNAL_SAMPLE_RATE as usize / 4;

#[derive(Default)]
struct State {
    samples: Vec<f32>,
    /// Capture instant of the first sample.
    start: Option<Instant>,
    gaps: Vec<Gap>,
    /// Silence the capture did not deliver, counted in the gaps.
    missing: u64,
    glitched: u64,
    opened: usize,
}

/// What the engine captured from the application.
#[derive(Clone, Default)]
pub struct Captured(Arc<Mutex<State>>);

impl std::fmt::Debug for Captured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Lengths only: never the audio.
        let state = self.lock();
        f.debug_struct("Captured")
            .field("samples", &state.samples.len())
            .field("gaps", &state.gaps.len())
            .field("opened", &state.opened)
            .finish()
    }
}

impl Captured {
    /// Samples captured so far.
    pub fn samples(&self) -> Vec<f32> {
        self.lock().samples.clone()
    }

    /// When each captured sample was captured, once the capture delivered.
    pub fn timeline(&self) -> Option<Timeline> {
        let state = self.lock();
        state
            .start
            .map(|start| Timeline::new(start, state.gaps.clone()))
    }

    /// Samples the captures lost (read too late), summed over every
    /// capture the engine opened.
    pub fn glitched(&self) -> u64 {
        self.lock().glitched
    }

    /// How many times the engine opened the capture.
    pub fn opened(&self) -> usize {
        self.lock().opened
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Appends `samples`, read at `now`: the last one was captured about
    /// then.
    fn push(&self, samples: &[f32], now: Instant) {
        let mut state = self.lock();
        let ahead = Duration::from_secs_f64(samples.len() as f64 / f64::from(INTERNAL_SAMPLE_RATE));
        let first = now.checked_sub(ahead).unwrap_or(now);
        let Some(start) = state.start else {
            state.start = Some(first);
            state.samples.extend_from_slice(samples);
            return;
        };
        // Position of the first new sample on the wall clock, against what
        // was recorded: a long shortfall is silence the capture never gave.
        let elapsed = first.saturating_duration_since(start).as_secs_f64();
        let due = (elapsed * f64::from(INTERNAL_SAMPLE_RATE)) as usize;
        let held = state.samples.len() + usize::try_from(state.missing).unwrap_or(usize::MAX);
        if due > held + GAP_TOLERANCE {
            let silence = (due - held) as u64;
            let at = state.samples.len();
            state.gaps.push(Gap {
                at,
                samples: silence,
            });
            state.missing += silence;
        }
        state.samples.extend_from_slice(samples);
    }
}

/// A capture that keeps what it delivers.
struct TeeSource {
    inner: Box<dyn AudioSource>,
    captured: Captured,
    /// Lost samples this capture reported so far (its own count).
    glitched: u64,
}

impl AudioSource for TeeSource {
    fn read(&mut self, out: &mut [f32]) -> usize {
        let read = self.inner.read(out);
        if read > 0 {
            self.captured.push(&out[..read], Instant::now());
        }
        let glitched = self.inner.health().glitched_samples;
        if glitched > self.glitched {
            self.captured.lock().glitched += glitched - self.glitched;
            self.glitched = glitched;
        }
        read
    }

    fn available(&self) -> usize {
        self.inner.available()
    }

    fn set_notify(&mut self, notify: Notify) {
        self.inner.set_notify(notify);
    }

    fn health(&self) -> StreamHealth {
        self.inner.health()
    }
}

/// The system's applications, every capture kept in `captured`.
pub struct TeeAppCatalog {
    inner: Arc<dyn AppAudioCatalog>,
    captured: Captured,
}

impl std::fmt::Debug for TeeAppCatalog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TeeAppCatalog")
            .field("captured", &self.captured)
            .finish_non_exhaustive()
    }
}

impl TeeAppCatalog {
    /// Wraps `inner`.
    pub fn new(inner: Arc<dyn AppAudioCatalog>, captured: Captured) -> Self {
        Self { inner, captured }
    }
}

impl AppAudioCatalog for TeeAppCatalog {
    fn is_supported(&self) -> bool {
        self.inner.is_supported()
    }

    fn list(&self) -> Result<Vec<AppAudioInfo>, ErrorCode> {
        self.inner.list()
    }

    fn open_capture(&self, app: &AppId) -> Result<Box<dyn AudioSource>, ErrorCode> {
        let inner = self.inner.open_capture(app)?;
        self.captured.lock().opened += 1;
        Ok(Box::new(TeeSource {
            inner,
            captured: self.captured.clone(),
            glitched: 0,
        }))
    }

    fn set_change_notify(&self, notify: Notify) {
        self.inner.set_change_notify(notify);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_the_capture_on_the_wall_clock() {
        let captured = Captured::default();
        assert_eq!(captured.timeline(), None);
        let now = Instant::now();
        let block = vec![0.0_f32; 480];
        captured.push(&block, now);
        captured.push(&block, now + Duration::from_millis(10));
        // One second without delivery: silence the capture never gave.
        captured.push(&block, now + Duration::from_millis(1_020));
        let timeline = captured.timeline().expect("started");
        let start = now - Duration::from_millis(10);
        assert!(timeline.seconds_from(start, 0).abs() < 1e-6);
        let third = timeline.seconds_from(start, 960);
        assert!((third - 1.02).abs() < 0.002, "{third}");
        assert_eq!(captured.samples().len(), 1_440);
    }

    #[test]
    fn debug_shows_no_samples() {
        let captured = Captured::default();
        captured.push(&[0.123; 4], Instant::now());
        let text = format!("{captured:?}");
        assert!(!text.contains("0.123"), "{text}");
    }
}
