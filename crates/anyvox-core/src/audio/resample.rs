//! Sample-rate conversion (48 kHz to 16 kHz, 24 kHz or 16 kHz to 48 kHz).
//!
//! All conversions have integer ratios, so a plain polyphase FIR filter is
//! enough; no external crate is needed (the drift between two hardware
//! clocks is handled separately, see [`super::drift`]).
//!
//! The low-pass filter is a windowed sinc with a Kaiser window
//! (β = 8, about 80 dB of stop-band rejection), normalised to unity gain at
//! 0 Hz:
//!
//! - [`Decimator::uplink`] (48 → 16 kHz): 120 taps, cut-off 7 kHz; flat to
//!   about 6 kHz, rejects from about 8 kHz (the new Nyquist frequency).
//! - [`Interpolator::downlink`] (24 → 48 kHz): 96 taps, cut-off 11 kHz;
//!   flat to about 10 kHz, rejects the images from about 12.5 kHz.
//! - [`Interpolator::from_uplink`] (16 → 48 kHz): the uplink filter again.
//!
//! Coefficients and history are allocated once, at construction. Processing
//! never allocates and keeps its state between calls, so audio can be fed in
//! slices of any size.

use std::f64::consts::PI;
use std::fmt;

use super::format::{DOWNLINK_SAMPLE_RATE, INTERNAL_SAMPLE_RATE, UPLINK_SAMPLE_RATE};

/// Kaiser window shape parameter shared by both filters.
const KAISER_BETA: f64 = 8.0;

/// Taps of the filter between 48 and 16 kHz (a multiple of the factor).
const UPLINK_TAPS: usize = 120;

/// Cut-off of the filter between 48 and 16 kHz, in hertz.
const UPLINK_CUTOFF_HZ: f64 = 7_000.0;

/// Taps of the 24 → 48 kHz anti-imaging filter (a multiple of the factor).
const DOWNLINK_TAPS: usize = 96;

/// Cut-off of the 24 → 48 kHz filter, in hertz.
const DOWNLINK_CUTOFF_HZ: f64 = 11_000.0;

/// Designs a linear-phase low-pass FIR filter of `taps` coefficients with
/// its cut-off at `cutoff` (fraction of the sample rate, below 0.5), Kaiser
/// window of shape `beta`, normalised so the coefficients sum to one.
fn design_lowpass(taps: usize, cutoff: f64, beta: f64) -> Vec<f64> {
    let centre = (taps as f64 - 1.0) / 2.0;
    let norm = bessel_i0(beta);
    let mut coefficients: Vec<f64> = (0..taps)
        .map(|n| {
            let x = n as f64 - centre;
            let sinc = if x == 0.0 {
                2.0 * cutoff
            } else {
                (2.0 * PI * cutoff * x).sin() / (PI * x)
            };
            let ratio = if centre == 0.0 { 0.0 } else { x / centre };
            let window = bessel_i0(beta * (1.0 - ratio * ratio).max(0.0).sqrt()) / norm;
            sinc * window
        })
        .collect();
    let sum: f64 = coefficients.iter().sum();
    coefficients.iter_mut().for_each(|c| *c /= sum);
    coefficients
}

/// Modified Bessel function of the first kind, order zero (power series).
fn bessel_i0(x: f64) -> f64 {
    let half = x / 2.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..64 {
        term *= (half / k as f64) * (half / k as f64);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

/// Sliding window over the most recent input samples, stored twice so the
/// window is always one contiguous slice (oldest first).
#[derive(Clone)]
struct History {
    buffer: Box<[f32]>,
    len: usize,
    next: usize,
}

impl History {
    fn new(len: usize) -> Self {
        Self {
            buffer: vec![0.0; 2 * len].into_boxed_slice(),
            len,
            next: 0,
        }
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.next] = sample;
        self.buffer[self.next + self.len] = sample;
        self.next = (self.next + 1) % self.len;
    }

    /// The last `len` samples, oldest first.
    fn window(&self) -> &[f32] {
        &self.buffer[self.next..self.next + self.len]
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.next = 0;
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// Lowers the sample rate by an integer factor after low-pass filtering.
#[derive(Clone)]
pub struct Decimator {
    factor: usize,
    /// Coefficients in window order (oldest sample first).
    taps: Box<[f32]>,
    history: History,
    phase: usize,
}

impl Decimator {
    /// Decimator from the internal rate (48 kHz) to the uplink rate (16 kHz).
    pub fn uplink() -> Self {
        let factor = (INTERNAL_SAMPLE_RATE / UPLINK_SAMPLE_RATE) as usize;
        let cutoff = UPLINK_CUTOFF_HZ / f64::from(INTERNAL_SAMPLE_RATE);
        Self::new(factor, &design_lowpass(UPLINK_TAPS, cutoff, KAISER_BETA))
    }

    fn new(factor: usize, coefficients: &[f64]) -> Self {
        // A symmetric filter reads the same in window order.
        let taps: Box<[f32]> = coefficients.iter().rev().map(|c| *c as f32).collect();
        Self {
            factor,
            history: History::new(taps.len()),
            taps,
            phase: 0,
        }
    }

    /// Largest number of output samples `input_len` input samples can yield.
    pub fn max_output(&self, input_len: usize) -> usize {
        input_len.div_ceil(self.factor)
    }

    /// Filters `input` and writes one output sample per `factor` input
    /// samples into `output`; returns how many were written. `output` should
    /// hold [`Decimator::max_output`] samples: extra output is dropped.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) -> usize {
        let mut written = 0;
        for sample in input {
            self.history.push(*sample);
            self.phase += 1;
            if self.phase == self.factor {
                self.phase = 0;
                if let Some(out) = output.get_mut(written) {
                    *out = dot(&self.taps, self.history.window());
                    written += 1;
                }
            }
        }
        written
    }

    /// Delay added by the filter, in input samples.
    pub fn delay(&self) -> f32 {
        (self.taps.len() as f32 - 1.0) / 2.0
    }

    /// Forgets past input, as if freshly built.
    pub fn reset(&mut self) {
        self.history.clear();
        self.phase = 0;
    }
}

impl fmt::Debug for Decimator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Decimator")
            .field("factor", &self.factor)
            .field("taps", &self.taps.len())
            .finish()
    }
}

/// Raises the sample rate by an integer factor, filtering out the images.
#[derive(Clone)]
pub struct Interpolator {
    factor: usize,
    /// One coefficient set per output phase, in window order, scaled by
    /// `factor` to keep unity gain.
    phases: Box<[Box<[f32]>]>,
    history: History,
}

impl Interpolator {
    /// Interpolator from the downlink rate (24 kHz) to the internal rate (48 kHz).
    pub fn downlink() -> Self {
        let factor = (INTERNAL_SAMPLE_RATE / DOWNLINK_SAMPLE_RATE) as usize;
        let cutoff = DOWNLINK_CUTOFF_HZ / f64::from(INTERNAL_SAMPLE_RATE);
        Self::new(factor, &design_lowpass(DOWNLINK_TAPS, cutoff, KAISER_BETA))
    }

    /// Interpolator from the uplink rate (16 kHz) back to the internal rate
    /// (48 kHz).
    pub fn from_uplink() -> Self {
        let factor = (INTERNAL_SAMPLE_RATE / UPLINK_SAMPLE_RATE) as usize;
        let cutoff = UPLINK_CUTOFF_HZ / f64::from(INTERNAL_SAMPLE_RATE);
        Self::new(factor, &design_lowpass(UPLINK_TAPS, cutoff, KAISER_BETA))
    }

    fn new(factor: usize, coefficients: &[f64]) -> Self {
        let per_phase = coefficients.len() / factor;
        let phases = (0..factor)
            .map(|phase| {
                (0..per_phase)
                    .map(|j| {
                        // Window position j holds input x[n - (per_phase - 1 - j)].
                        let k = per_phase - 1 - j;
                        (coefficients[phase + k * factor] * factor as f64) as f32
                    })
                    .collect()
            })
            .collect();
        Self {
            factor,
            phases,
            history: History::new(per_phase),
        }
    }

    /// Number of output samples `input_len` input samples yield.
    pub fn output_len(&self, input_len: usize) -> usize {
        input_len * self.factor
    }

    /// Writes `factor` output samples per input sample into `output` and
    /// returns how many were written. Input that does not fit in `output`
    /// (see [`Interpolator::output_len`]) is left unprocessed: the return
    /// value tells how far it got.
    pub fn process(&mut self, input: &[f32], output: &mut [f32]) -> usize {
        let mut written = 0;
        for sample in input {
            if written + self.factor > output.len() {
                break;
            }
            self.history.push(*sample);
            let window = self.history.window();
            for phase in &self.phases {
                output[written] = dot(phase, window);
                written += 1;
            }
        }
        written
    }

    /// Delay added by the filter, in output samples.
    pub fn delay(&self) -> f32 {
        (self.phases.len() * self.history.len) as f32 / 2.0 - 0.5
    }

    /// Forgets past input, as if freshly built.
    pub fn reset(&mut self) {
        self.history.clear();
    }
}

impl fmt::Debug for Interpolator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Interpolator")
            .field("factor", &self.factor)
            .field("taps", &(self.factor * self.history.len))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: f64, freq: f64, len: usize) -> Vec<f32> {
        (0..len)
            .map(|n| (0.5 * (2.0 * PI * freq * n as f64 / rate).sin()) as f32)
            .collect()
    }

    fn rms(samples: &[f32]) -> f64 {
        let energy: f64 = samples.iter().map(|s| f64::from(*s).powi(2)).sum();
        (energy / samples.len() as f64).sqrt()
    }

    fn gain_db(output: &[f32], skip: usize) -> f64 {
        20.0 * (rms(&output[skip..]) / (0.5 / 2.0_f64.sqrt())).log10()
    }

    #[test]
    fn filters_have_unity_dc_gain() {
        let taps = design_lowpass(UPLINK_TAPS, 7.0 / 48.0, KAISER_BETA);
        assert!((taps.iter().sum::<f64>() - 1.0).abs() < 1e-12);
        assert!((taps[0] - taps[UPLINK_TAPS - 1]).abs() < 1e-15);
    }

    #[test]
    fn decimator_passes_speech_band_flat() {
        for freq in [300.0, 1_000.0, 3_400.0, 5_000.0] {
            let mut decimator = Decimator::uplink();
            let input = sine(48_000.0, freq, 48_000);
            let mut output = vec![0.0; decimator.max_output(input.len())];
            let n = decimator.process(&input, &mut output);
            assert_eq!(n, 16_000);
            let gain = gain_db(&output, 100);
            assert!(gain.abs() <= 0.5, "{freq} Hz: {gain} dB");
        }
    }

    #[test]
    fn decimator_rejects_aliases() {
        for freq in [9_000.0, 12_000.0, 20_000.0] {
            let mut decimator = Decimator::uplink();
            let input = sine(48_000.0, freq, 48_000);
            let mut output = vec![0.0; 16_000];
            decimator.process(&input, &mut output);
            let gain = gain_db(&output, 100);
            assert!(gain < -60.0, "{freq} Hz: {gain} dB");
        }
    }

    #[test]
    fn interpolator_passes_band_and_rejects_images() {
        for freq in [300.0, 1_000.0, 5_000.0, 9_000.0] {
            let mut interpolator = Interpolator::downlink();
            let input = sine(24_000.0, freq, 24_000);
            let mut output = vec![0.0; interpolator.output_len(input.len())];
            assert_eq!(interpolator.process(&input, &mut output), 48_000);
            let gain = gain_db(&output, 200);
            assert!(gain.abs() <= 0.5, "{freq} Hz: {gain} dB");
            // Images at 24 kHz − f would show as a residual against a pure
            // sine at f, delayed by the filter.
            let delay = f64::from(interpolator.delay());
            let error: Vec<f32> = output
                .iter()
                .enumerate()
                .skip(200)
                .map(|(m, y)| {
                    let t = (m as f64 - delay) / 48_000.0;
                    y - (0.5 * (2.0 * PI * freq * t).sin()) as f32
                })
                .collect();
            let residual_db = 20.0 * (rms(&error) / (0.5 / 2.0_f64.sqrt())).log10();
            if freq <= 5_000.0 {
                assert!(residual_db < -50.0, "{freq} Hz: residual {residual_db} dB");
            }
        }
    }

    #[test]
    fn interpolator_from_uplink_passes_speech_band_flat() {
        for freq in [300.0, 1_000.0, 3_400.0, 5_000.0] {
            let mut interpolator = Interpolator::from_uplink();
            let input = sine(16_000.0, freq, 16_000);
            let mut output = vec![0.0; interpolator.output_len(input.len())];
            assert_eq!(interpolator.process(&input, &mut output), 48_000);
            let gain = gain_db(&output, 200);
            assert!(gain.abs() <= 0.5, "{freq} Hz: {gain} dB");
        }
    }

    #[test]
    fn streaming_matches_one_shot() {
        let input = sine(48_000.0, 1_000.0, 4_800);
        let mut one_shot = Decimator::uplink();
        let mut whole = vec![0.0; 1_600];
        one_shot.process(&input, &mut whole);

        let mut streamed = Decimator::uplink();
        let mut pieces = Vec::new();
        let mut scratch = [0.0; 64];
        for piece in input.chunks(37) {
            let n = streamed.process(piece, &mut scratch);
            pieces.extend_from_slice(&scratch[..n]);
        }
        assert_eq!(pieces, whole);
    }

    #[test]
    fn interpolator_stops_when_output_is_full() {
        let mut interpolator = Interpolator::downlink();
        let mut output = [0.0; 5];
        assert_eq!(interpolator.process(&[0.1; 4], &mut output), 4);
    }
}
