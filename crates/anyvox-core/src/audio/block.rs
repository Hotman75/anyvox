//! Fixed-size processing block in the internal format.

use std::fmt;

use super::format::BLOCK_SAMPLES;

/// One 10 ms block of mono `f32` samples at 48 kHz.
///
/// Stored inline so pipeline stages never allocate. Its `Debug` output never
/// shows sample values (no audio in logs).
#[derive(Clone, Copy, PartialEq)]
pub struct AudioBlock {
    samples: [f32; BLOCK_SAMPLES],
}

impl AudioBlock {
    /// A block of digital silence.
    pub const fn silence() -> Self {
        Self {
            samples: [0.0; BLOCK_SAMPLES],
        }
    }

    /// Builds a block from exactly [`BLOCK_SAMPLES`] samples.
    pub const fn from_array(samples: [f32; BLOCK_SAMPLES]) -> Self {
        Self { samples }
    }

    /// Read access to the samples.
    pub fn samples(&self) -> &[f32; BLOCK_SAMPLES] {
        &self.samples
    }

    /// Write access to the samples.
    pub fn samples_mut(&mut self) -> &mut [f32; BLOCK_SAMPLES] {
        &mut self.samples
    }
}

impl Default for AudioBlock {
    fn default() -> Self {
        Self::silence()
    }
}

impl fmt::Debug for AudioBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AudioBlock")
            .field("samples", &BLOCK_SAMPLES)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_all_zero() {
        assert!(AudioBlock::silence().samples().iter().all(|s| *s == 0.0));
    }

    #[test]
    fn debug_hides_samples() {
        let mut block = AudioBlock::silence();
        block.samples_mut()[0] = 0.123_456;
        let text = format!("{block:?}");
        assert!(!text.contains("0.123"));
    }
}
