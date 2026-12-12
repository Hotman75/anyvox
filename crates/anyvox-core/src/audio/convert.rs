//! Conversion between `f32` and PCM16, and channel mixing.
//!
//! Scale: `i16::MIN` maps to `-1.0` and a sample `s` to `s / 32768`, so a
//! PCM16 → `f32` → PCM16 round trip is exact. `f32` values outside
//! `[-1.0, 1.0)` are clipped; NaN becomes 0. No function allocates.

/// Full-scale divisor between PCM16 and `f32`.
const SCALE: f32 = 32_768.0;

/// Converts one `f32` sample to PCM16, rounding to nearest and clipping.
pub fn f32_to_i16(sample: f32) -> i16 {
    // `as` saturates out-of-range values and maps NaN to 0.
    (sample * SCALE).round() as i16
}

/// Converts one PCM16 sample to `f32` in `[-1.0, 1.0)`.
pub fn i16_to_f32(sample: i16) -> f32 {
    f32::from(sample) / SCALE
}

/// Converts `input` into `output`, sample by sample, and returns how many
/// were converted (the shorter of the two lengths).
pub fn f32_to_pcm16(input: &[f32], output: &mut [i16]) -> usize {
    let count = input.len().min(output.len());
    for (out, sample) in output.iter_mut().zip(input) {
        *out = f32_to_i16(*sample);
    }
    count
}

/// Converts `input` into `output`, sample by sample, and returns how many
/// were converted (the shorter of the two lengths).
pub fn pcm16_to_f32(input: &[i16], output: &mut [f32]) -> usize {
    let count = input.len().min(output.len());
    for (out, sample) in output.iter_mut().zip(input) {
        *out = i16_to_f32(*sample);
    }
    count
}

/// Mixes interleaved frames of `channels` samples down to mono by averaging
/// them. Writes one sample per whole frame, up to `output.len()`, and returns
/// how many were written. A trailing partial frame is ignored; zero channels
/// writes nothing.
pub fn downmix_interleaved(input: &[f32], channels: usize, output: &mut [f32]) -> usize {
    if channels == 0 {
        return 0;
    }
    if channels == 1 {
        let count = input.len().min(output.len());
        output[..count].copy_from_slice(&input[..count]);
        return count;
    }
    let gain = 1.0 / channels as f32;
    let mut count = 0;
    for (out, frame) in output.iter_mut().zip(input.chunks_exact(channels)) {
        *out = frame.iter().sum::<f32>() * gain;
        count += 1;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm16_round_trip_is_exact() {
        for sample in [i16::MIN, -12_345, -1, 0, 1, 12_345, i16::MAX] {
            assert_eq!(f32_to_i16(i16_to_f32(sample)), sample);
        }
    }

    #[test]
    fn clips_and_handles_nan() {
        assert_eq!(f32_to_i16(1.0), i16::MAX);
        assert_eq!(f32_to_i16(3.0), i16::MAX);
        assert_eq!(f32_to_i16(-1.0), i16::MIN);
        assert_eq!(f32_to_i16(-3.0), i16::MIN);
        assert_eq!(f32_to_i16(f32::NAN), 0);
        assert_eq!(f32_to_i16(0.5), 16_384);
    }

    #[test]
    fn slices_convert_shorter_length() {
        let mut pcm = [0_i16; 2];
        assert_eq!(f32_to_pcm16(&[0.5, -0.5, 0.25], &mut pcm), 2);
        assert_eq!(pcm, [16_384, -16_384]);
        let mut float = [0.0_f32; 3];
        assert_eq!(pcm16_to_f32(&pcm, &mut float), 2);
        assert_eq!(float, [0.5, -0.5, 0.0]);
    }

    #[test]
    fn downmix_averages_frames() {
        let stereo = [1.0, 0.0, 0.5, 0.5, -1.0, 1.0, 0.7];
        let mut mono = [9.0; 4];
        assert_eq!(downmix_interleaved(&stereo, 2, &mut mono), 3);
        assert_eq!(&mono[..3], &[0.5, 0.5, 0.0]);
        assert_eq!(downmix_interleaved(&stereo, 0, &mut mono), 0);
        assert_eq!(downmix_interleaved(&stereo[..2], 1, &mut mono), 2);
    }
}
