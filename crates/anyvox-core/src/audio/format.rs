//! Sample rates, block sizes and chunk sizes shared by the whole pipeline.
//!
//! The internal format is mono `f32` at 48 kHz, in `[-1.0, 1.0]`. Adapters
//! convert at the edge (channel mixing included).

use std::time::Duration;

/// Sample rate of the internal audio format, in hertz.
pub const INTERNAL_SAMPLE_RATE: u32 = 48_000;

/// Duration of one processing block.
pub const BLOCK_DURATION: Duration = Duration::from_millis(10);

/// Samples in one processing block at the internal rate.
pub const BLOCK_SAMPLES: usize = samples_in(INTERNAL_SAMPLE_RATE, BLOCK_DURATION);

/// Sample rate of the PCM16 mono audio sent to a translation session, in hertz.
pub const UPLINK_SAMPLE_RATE: u32 = 16_000;

/// Sample rate of the PCM16 mono audio received from a translation session, in hertz.
pub const DOWNLINK_SAMPLE_RATE: u32 = 24_000;

/// Duration of one uplink chunk sent to a translation session.
pub const UPLINK_CHUNK_DURATION: Duration = Duration::from_millis(100);

/// Samples in one uplink chunk.
pub const UPLINK_CHUNK_SAMPLES: usize = samples_in(UPLINK_SAMPLE_RATE, UPLINK_CHUNK_DURATION);

/// Bytes in one uplink chunk (PCM16, two bytes per sample).
pub const UPLINK_CHUNK_BYTES: usize = UPLINK_CHUNK_SAMPLES * 2;

/// Number of whole samples covering `duration` at `sample_rate` (rounded
/// down), at most `usize::MAX`.
pub const fn samples_in(sample_rate: u32, duration: Duration) -> usize {
    // `u128::from` and `usize::try_from` are not const: widened by `as`
    // (lossless), narrowed only below the ceiling.
    let samples = sample_rate as u128 * duration.as_nanos() / 1_000_000_000;
    if samples > usize::MAX as u128 {
        usize::MAX
    } else {
        samples as usize
    }
}

/// Duration covered by `samples` at `sample_rate`, at most `u64::MAX`
/// nanoseconds (a sample rate of zero covers no time).
pub fn duration_of(sample_rate: u32, samples: usize) -> Duration {
    let Some(rate) = std::num::NonZeroU32::new(sample_rate) else {
        return Duration::ZERO;
    };
    let samples = u128::try_from(samples).unwrap_or(u128::MAX);
    let nanos = samples.saturating_mul(1_000_000_000) / u128::from(rate.get());
    Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_is_480_samples() {
        assert_eq!(BLOCK_SAMPLES, 480);
    }

    #[test]
    fn uplink_chunk_is_3200_bytes() {
        assert_eq!(UPLINK_CHUNK_SAMPLES, 1_600);
        assert_eq!(UPLINK_CHUNK_BYTES, 3_200);
    }

    #[test]
    fn duration_round_trips() {
        let d = Duration::from_millis(250);
        assert_eq!(
            duration_of(DOWNLINK_SAMPLE_RATE, samples_in(DOWNLINK_SAMPLE_RATE, d)),
            d
        );
    }
}
