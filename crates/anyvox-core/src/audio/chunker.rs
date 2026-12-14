//! Splits uplink audio into 100 ms chunks of 3,200 bytes.
//!
//! Samples are PCM16 mono at 16 kHz; every chunk handed out holds exactly
//! [`UPLINK_CHUNK_SAMPLES`] samples ([`UPLINK_CHUNK_BYTES`](super::format::UPLINK_CHUNK_BYTES) bytes). The last
//! partial chunk of an utterance is padded with zeros by
//! [`Chunker::flush_padded`]. Storage is inline: nothing allocates.

use std::fmt;

use super::format::UPLINK_CHUNK_SAMPLES;

/// One uplink chunk: 100 ms of PCM16 mono at 16 kHz.
pub type UplinkChunk = [i16; UPLINK_CHUNK_SAMPLES];

/// Accumulates samples and hands out whole chunks.
#[derive(Clone)]
pub struct Chunker {
    buffer: UplinkChunk,
    len: usize,
}

impl Chunker {
    /// An empty chunker.
    pub const fn new() -> Self {
        Self {
            buffer: [0; UPLINK_CHUNK_SAMPLES],
            len: 0,
        }
    }

    /// Appends `samples`, calling `on_chunk` for every chunk completed.
    pub fn push(&mut self, mut samples: &[i16], mut on_chunk: impl FnMut(&UplinkChunk)) {
        while !samples.is_empty() {
            let take = (UPLINK_CHUNK_SAMPLES - self.len).min(samples.len());
            self.buffer[self.len..self.len + take].copy_from_slice(&samples[..take]);
            self.len += take;
            samples = &samples[take..];
            if self.len == UPLINK_CHUNK_SAMPLES {
                on_chunk(&self.buffer);
                self.len = 0;
            }
        }
    }

    /// Pads the partial chunk with zeros and hands it to `on_chunk`. Returns
    /// whether a chunk was produced (nothing is produced when empty).
    pub fn flush_padded(&mut self, on_chunk: impl FnOnce(&UplinkChunk)) -> bool {
        if self.len == 0 {
            return false;
        }
        self.buffer[self.len..].fill(0);
        on_chunk(&self.buffer);
        self.len = 0;
        true
    }

    /// Samples waiting for a full chunk.
    pub fn pending(&self) -> usize {
        self.len
    }

    /// The samples waiting for a full chunk, oldest first.
    pub fn pending_samples(&self) -> &[i16] {
        &self.buffer[..self.len]
    }

    /// Drops the partial chunk.
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl Default for Chunker {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Chunker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Chunker")
            .field("pending", &self.len)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::UPLINK_CHUNK_BYTES;

    #[test]
    fn chunks_are_exactly_3200_bytes() {
        let mut chunker = Chunker::new();
        let mut chunks: Vec<Vec<i16>> = Vec::new();
        let input: Vec<i16> = (0..5_000).map(|v| v as i16).collect();
        for piece in input.chunks(333) {
            chunker.push(piece, |c| chunks.push(c.to_vec()));
        }
        assert_eq!(chunks.len(), 3);
        for chunk in &chunks {
            assert_eq!(std::mem::size_of_val(chunk.as_slice()), UPLINK_CHUNK_BYTES);
        }
        let joined: Vec<i16> = chunks.concat();
        assert_eq!(joined, input[..4_800]);
        assert_eq!(chunker.pending(), 200);
    }

    #[test]
    fn flush_pads_with_zeros() {
        let mut chunker = Chunker::new();
        chunker.push(&[7; 10], |_| panic!("no full chunk yet"));
        let mut flushed = Vec::new();
        assert!(chunker.flush_padded(|c| flushed = c.to_vec()));
        assert_eq!(flushed.len(), UPLINK_CHUNK_SAMPLES);
        assert!(flushed[..10].iter().all(|s| *s == 7));
        assert!(flushed[10..].iter().all(|s| *s == 0));
        assert!(!chunker.flush_padded(|_| panic!("nothing pending")));
    }
}
