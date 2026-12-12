//! Peak and RMS level measurement for the meters.
//!
//! Levels are computed on audio threads without allocating; [`PeakCell`]
//! hands the peak to the thread that emits meter updates (30 Hz at most).

use std::sync::atomic::{AtomicU32, Ordering};

/// Lowest level reported in decibels, used for digital silence.
pub const SILENCE_DBFS: f32 = -120.0;

/// Linear levels of a stretch of audio, in `[0.0, 1.0]` for in-range audio.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    /// Largest absolute sample value.
    pub peak: f32,
    /// Root mean square.
    pub rms: f32,
}

impl Level {
    /// Peak and RMS of `samples`; zero for an empty slice. NaN samples are ignored.
    pub fn measure(samples: &[f32]) -> Self {
        let mut meter = LevelMeter::new();
        meter.observe(samples);
        meter.take()
    }
}

/// Converts a linear amplitude to decibels relative to full scale, floored
/// at [`SILENCE_DBFS`].
pub fn to_dbfs(linear: f32) -> f32 {
    if linear.is_nan() || linear <= 0.0 {
        return SILENCE_DBFS;
    }
    (20.0 * linear.log10()).max(SILENCE_DBFS)
}

/// Accumulates peak and RMS over successive slices until [`LevelMeter::take`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LevelMeter {
    peak: f32,
    sum_of_squares: f64,
    count: u64,
}

impl LevelMeter {
    /// An empty meter.
    pub const fn new() -> Self {
        Self {
            peak: 0.0,
            sum_of_squares: 0.0,
            count: 0,
        }
    }

    /// Adds `samples` to the measurement; NaN samples are ignored.
    pub fn observe(&mut self, samples: &[f32]) {
        for sample in samples.iter().filter(|s| !s.is_nan()) {
            self.peak = self.peak.max(sample.abs());
            self.sum_of_squares += f64::from(*sample) * f64::from(*sample);
            self.count += 1;
        }
    }

    /// Returns the levels measured since the last call and starts afresh.
    pub fn take(&mut self) -> Level {
        let level = if self.count == 0 {
            Level::default()
        } else {
            Level {
                peak: self.peak,
                rms: (self.sum_of_squares / self.count as f64).sqrt() as f32,
            }
        };
        *self = Self::new();
        level
    }
}

/// Highest peak seen since the last read, shared between an audio thread
/// (writer) and the meter thread (reader) without locking.
///
/// Non-negative `f32` values order like their bit patterns, so the peak is
/// kept with an atomic maximum on the bits.
#[derive(Debug, Default)]
pub struct PeakCell {
    bits: AtomicU32,
}

impl PeakCell {
    /// A cell holding zero.
    pub const fn new() -> Self {
        Self {
            bits: AtomicU32::new(0),
        }
    }

    /// Raises the stored peak to `peak` if it is higher; NaN and negative
    /// values are ignored.
    pub fn record(&self, peak: f32) {
        if peak > 0.0 {
            self.bits.fetch_max(peak.to_bits(), Ordering::Relaxed);
        }
    }

    /// Returns the highest peak since the last call and resets it to zero.
    pub fn take(&self) -> f32 {
        f32::from_bits(self.bits.swap(0, Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_square_wave() {
        let level = Level::measure(&[0.5, -0.5, 0.5, -0.5]);
        assert_eq!(level.peak, 0.5);
        assert!((level.rms - 0.5).abs() < 1e-6);
        assert_eq!(Level::measure(&[]), Level::default());
    }

    #[test]
    fn meter_accumulates_then_resets() {
        let mut meter = LevelMeter::new();
        meter.observe(&[0.1, f32::NAN]);
        meter.observe(&[-0.8]);
        let level = meter.take();
        assert_eq!(level.peak, 0.8);
        assert_eq!(meter.take(), Level::default());
    }

    #[test]
    fn dbfs_conversion() {
        assert!(to_dbfs(1.0).abs() < 1e-6);
        assert!((to_dbfs(0.1) + 20.0).abs() < 1e-4);
        assert_eq!(to_dbfs(0.0), SILENCE_DBFS);
        assert_eq!(to_dbfs(f32::NAN), SILENCE_DBFS);
    }

    #[test]
    fn peak_cell_keeps_maximum() {
        let cell = PeakCell::new();
        cell.record(0.2);
        cell.record(0.7);
        cell.record(0.3);
        cell.record(f32::NAN);
        assert_eq!(cell.take(), 0.7);
        assert_eq!(cell.take(), 0.0);
    }
}
