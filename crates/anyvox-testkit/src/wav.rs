//! WAV reading (mixed down to mono `f32`) and writing (PCM16 mono).

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, Write};
use std::path::Path;

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};

/// Decoded WAV content, channels averaged to mono.
#[derive(Clone, Debug, PartialEq)]
pub struct WavAudio {
    /// Sample rate in hertz.
    pub sample_rate: u32,
    /// Mono samples in `[-1.0, 1.0]`.
    pub samples: Vec<f32>,
}

/// Reads a WAV file (integer 8-32 bits or float 32 bits, any channel count).
pub fn read_wav(path: impl AsRef<Path>) -> Result<WavAudio, hound::Error> {
    read_wav_from(BufReader::new(File::open(path)?))
}

/// Reads WAV data from any reader.
pub fn read_wav_from<R: Read>(reader: R) -> Result<WavAudio, hound::Error> {
    let reader = WavReader::new(reader)?;
    let spec = reader.spec();
    let interleaved: Vec<f32> = match spec.sample_format {
        SampleFormat::Float => reader.into_samples::<f32>().collect::<Result<_, _>>()?,
        SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .into_samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<Result<_, _>>()?
        }
    };
    let channels = usize::from(spec.channels.max(1));
    let samples = interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    Ok(WavAudio {
        sample_rate: spec.sample_rate,
        samples,
    })
}

/// Writes mono `f32` samples as a PCM16 WAV file, clamping to `[-1.0, 1.0]`.
pub fn write_wav(
    path: impl AsRef<Path>,
    sample_rate: u32,
    samples: &[f32],
) -> Result<(), hound::Error> {
    write_wav_to(BufWriter::new(File::create(path)?), sample_rate, samples)
}

/// Writes mono `f32` samples as PCM16 WAV data to any seekable writer.
pub fn write_wav_to<W: Write + Seek>(
    writer: W,
    sample_rate: u32,
    samples: &[f32],
) -> Result<(), hound::Error> {
    let pcm: Vec<i16> = samples.iter().map(|s| f32_to_i16(*s)).collect();
    write_pcm16_to(writer, sample_rate, &pcm)
}

/// Writes mono PCM16 samples (for example session audio) as WAV data.
pub fn write_pcm16_to<W: Write + Seek>(
    writer: W,
    sample_rate: u32,
    samples: &[i16],
) -> Result<(), hound::Error> {
    let spec = WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::new(writer, spec)?;
    for sample in samples {
        writer.write_sample(*sample)?;
    }
    writer.finalize()
}

fn f32_to_i16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signals::sine;
    use std::io::Cursor;
    use std::time::Duration;

    #[test]
    fn round_trips_within_pcm16_precision() {
        let original = sine(48_000, 440.0, 0.8, Duration::from_millis(50));
        let mut bytes = Cursor::new(Vec::new());
        write_wav_to(&mut bytes, 48_000, &original).unwrap();
        bytes.set_position(0);
        let decoded = read_wav_from(bytes).unwrap();
        assert_eq!(decoded.sample_rate, 48_000);
        assert_eq!(decoded.samples.len(), original.len());
        for (a, b) in original.iter().zip(&decoded.samples) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    #[test]
    fn clamps_out_of_range_samples() {
        let mut bytes = Cursor::new(Vec::new());
        write_wav_to(&mut bytes, 16_000, &[2.0, -2.0]).unwrap();
        bytes.set_position(0);
        let decoded = read_wav_from(bytes).unwrap();
        assert!((decoded.samples[0] - 1.0).abs() < 1e-3);
        assert!((decoded.samples[1] + 1.0).abs() < 1e-3);
    }

    #[test]
    fn mixes_stereo_to_mono() {
        let spec = WavSpec {
            channels: 2,
            sample_rate: 24_000,
            bits_per_sample: 32,
            sample_format: SampleFormat::Float,
        };
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = WavWriter::new(&mut bytes, spec).unwrap();
        for s in [0.5_f32, -0.5, 1.0, 0.0] {
            writer.write_sample(s).unwrap();
        }
        writer.finalize().unwrap();
        bytes.set_position(0);
        let decoded = read_wav_from(bytes).unwrap();
        assert_eq!(decoded.samples, vec![0.0, 0.5]);
        assert_eq!(decoded.sample_rate, 24_000);
    }

    #[test]
    fn writes_pcm16_session_audio() {
        let mut bytes = Cursor::new(Vec::new());
        write_pcm16_to(&mut bytes, 24_000, &[0, i16::MAX, i16::MIN]).unwrap();
        bytes.set_position(0);
        let decoded = read_wav_from(bytes).unwrap();
        assert_eq!(decoded.samples.len(), 3);
        assert_eq!(decoded.samples[2], -1.0);
    }

    #[test]
    fn reads_and_writes_files() {
        let path = std::env::temp_dir().join(format!("anyvox-testkit-{}.wav", std::process::id()));
        write_wav(&path, 48_000, &[0.0, 0.5]).unwrap();
        let decoded = read_wav(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(decoded.samples.len(), 2);
    }
}
