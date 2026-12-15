//! WAV answers of the speech model: RIFF, mono, 16-bit PCM at 24 kHz, the
//! documented default. Anything else is refused rather than played wrong.

use anyvox_core::audio::format::DOWNLINK_SAMPLE_RATE;

/// Format tag of linear PCM.
const PCM: u16 = 1;

/// The bytes are not a WAV file of the expected format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnsupportedWav;

/// Samples of the `data` chunk. A `data` size larger than the file (or
/// left unknown by a streamed answer) means "up to the end".
pub(crate) fn samples(bytes: &[u8]) -> Result<Vec<i16>, UnsupportedWav> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(UnsupportedWav);
    }
    let mut rest = &bytes[12..];
    let mut format_seen = false;
    while let Some((header, body)) = rest.split_at_checked(8) {
        let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let chunk = &body[..size.min(body.len())];
        match &header[..4] {
            b"fmt " => {
                check_format(chunk)?;
                format_seen = true;
            }
            b"data" if format_seen => return Ok(pcm16(chunk)),
            b"data" => return Err(UnsupportedWav),
            _ => {}
        }
        // Chunks are padded to an even size.
        let next = size.saturating_add(size % 2);
        rest = body.get(next..).unwrap_or_default();
    }
    Err(UnsupportedWav)
}

fn check_format(chunk: &[u8]) -> Result<(), UnsupportedWav> {
    if chunk.len() < 16 {
        return Err(UnsupportedWav);
    }
    let u16_at = |at: usize| u16::from_le_bytes([chunk[at], chunk[at + 1]]);
    let rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
    let expected =
        u16_at(0) == PCM && u16_at(2) == 1 && rate == DOWNLINK_SAMPLE_RATE && u16_at(14) == 16;
    expected.then_some(()).ok_or(UnsupportedWav)
}

fn pcm16(bytes: &[u8]) -> Vec<i16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A WAV file holding `samples`.
    pub(crate) fn wav(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let size = u32::try_from(samples.len() * 2).unwrap();
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend((36 + size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        out.extend(16_u32.to_le_bytes());
        out.extend(PCM.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2 * u32::from(channels)).to_le_bytes());
        out.extend((2 * channels).to_le_bytes());
        out.extend(16_u16.to_le_bytes());
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
        out
    }

    #[test]
    fn reads_the_documented_format() {
        assert_eq!(samples(&wav(24_000, 1, &[1, -2, 3])), Ok(vec![1, -2, 3]));
    }

    #[test]
    fn skips_other_chunks_and_accepts_an_unknown_length() {
        let mut bytes = wav(24_000, 1, &[5, 6]);
        bytes[40..44].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(samples(&bytes), Ok(vec![5, 6]));
        // An odd-sized chunk, padded, between the header and `fmt `.
        let mut bytes = wav(24_000, 1, &[5, 6]);
        bytes.splice(12..12, *b"LIST\x03\x00\x00\x00abc\x00");
        assert_eq!(samples(&bytes), Ok(vec![5, 6]));
    }

    #[test]
    fn refuses_other_formats_and_truncated_files() {
        assert_eq!(samples(&wav(48_000, 1, &[1])), Err(UnsupportedWav));
        assert_eq!(samples(&wav(24_000, 2, &[1, 1])), Err(UnsupportedWav));
        let whole = wav(24_000, 1, &[1, 2]);
        for length in 0..44 {
            assert_eq!(samples(&whole[..length]), Err(UnsupportedWav), "{length}");
        }
    }
}
