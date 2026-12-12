//! Stream format at the edge: WASAPI exchanges interleaved little-endian
//! `f32` at 48 kHz with the endpoint's own channel count (the audio engine
//! converts rate and sample type), and the core sees mono `f32` at 48 kHz.

use anyvox_core::audio::convert::downmix_interleaved;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use wasapi::{SampleType, WaveFormat};

/// Bytes per sample of the stream format.
pub(crate) const SAMPLE_BYTES: usize = 4;

/// Shared-mode stream format with `channels` channels.
pub(crate) fn stream_format(channels: usize) -> WaveFormat {
    WaveFormat::new(
        32,
        32,
        SampleType::Float,
        INTERNAL_SAMPLE_RATE as usize,
        channels,
        None,
    )
}

/// Decodes interleaved frames from `bytes` into `scratch`, mixes them down
/// to mono into `out` and returns the number of mono samples written.
///
/// `scratch` must hold `bytes.len() / 4` samples; nothing is allocated.
pub(crate) fn decode_to_mono(
    bytes: &[u8],
    channels: usize,
    scratch: &mut [f32],
    out: &mut [f32],
) -> usize {
    let mut decoded = 0;
    let (raw_samples, _) = bytes.as_chunks::<SAMPLE_BYTES>();
    for (sample, raw) in scratch.iter_mut().zip(raw_samples) {
        *sample = f32::from_le_bytes(*raw);
        decoded += 1;
    }
    downmix_interleaved(&scratch[..decoded], channels, out)
}

/// Copies each mono sample to every channel and appends the interleaved
/// little-endian bytes to `out`, which is cleared first.
///
/// Give `out` enough capacity up front so the audio thread never allocates.
pub(crate) fn encode_from_mono(mono: &[f32], channels: usize, out: &mut Vec<u8>) {
    out.clear();
    for sample in mono {
        let raw = sample.to_le_bytes();
        for _ in 0..channels {
            out.extend_from_slice(&raw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_round_trip_keeps_mono_content() {
        let mono = [0.5_f32, -0.25, 0.0, 1.0];
        let mut bytes = Vec::with_capacity(mono.len() * 2 * SAMPLE_BYTES);
        encode_from_mono(&mono, 2, &mut bytes);
        assert_eq!(bytes.len(), mono.len() * 2 * SAMPLE_BYTES);

        let mut scratch = [0.0; 8];
        let mut back = [0.0; 4];
        assert_eq!(decode_to_mono(&bytes, 2, &mut scratch, &mut back), 4);
        assert_eq!(back, mono);
    }

    #[test]
    fn downmix_averages_channels() {
        let frames = [1.0_f32, 0.0, 0.5, 0.5];
        let bytes: Vec<u8> = frames.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut scratch = [0.0; 4];
        let mut out = [0.0; 2];
        assert_eq!(decode_to_mono(&bytes, 2, &mut scratch, &mut out), 2);
        assert_eq!(out, [0.5, 0.5]);
    }

    #[test]
    fn format_is_float_48k() {
        let format = stream_format(2);
        assert_eq!(format.get_samplespersec(), INTERNAL_SAMPLE_RATE);
        assert_eq!(format.get_nchannels(), 2);
        assert_eq!(format.get_blockalign() as usize, 2 * SAMPLE_BYTES);
    }
}
