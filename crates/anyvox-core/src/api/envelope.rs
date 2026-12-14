//! Sound traces of one direction: levels in consecutive 20 ms windows, sent
//! in batches about 20 times a second while levels are subscribed. Levels
//! only, never audio.
//!
//! Window `first_seq + i` is the `i`-th entry of every list. Windows are
//! numbered on the engine clock (window `n` covers `[20n, 20n + 20)` ms
//! since its origin); a window sent again replaces the former one (audio
//! held while a session opened is marked sent once it goes out, a hole once
//! the translation comes back).

use std::time::Duration;

/// Length of one window.
pub const ENVELOPE_WINDOW: Duration = Duration::from_millis(20);

/// Quietest level kept, in dBFS (byte 0); 0 dBFS is byte 255.
pub const ENVELOPE_FLOOR_DBFS: f32 = -60.0;

/// Levels of consecutive windows of one direction.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnvelopeBatch {
    /// Number of the first window.
    pub first_seq: u64,
    /// Peak of the sound entering the direction (microphone, or the call
    /// application), as a [`level_byte`].
    pub captured: Vec<u8>,
    /// Peak of the sound actually sent to the translation service.
    pub sent: Vec<u8>,
    /// Peak of the translation played, after fades and gain.
    pub played: Vec<u8>,
    /// The translation ran dry in this window while a reply was playing.
    pub gap: Vec<bool>,
}

/// Byte level of a linear peak: 0..255 for -60..0 dBFS, 0 at or below
/// -60 dBFS (and for NaN), 255 at or above full scale.
pub fn level_byte(peak: f32) -> u8 {
    // NaN is silence too.
    if peak.is_nan() || peak <= 0.0 {
        return 0;
    }
    let db = 20.0 * peak.min(1.0).log10();
    if db <= ENVELOPE_FLOOR_DBFS {
        return 0;
    }
    let scaled = ((db - ENVELOPE_FLOOR_DBFS) / -ENVELOPE_FLOOR_DBFS * 255.0).round();
    // In 0..=255 by construction.
    scaled.clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_span_minus_sixty_to_zero_dbfs() {
        assert_eq!(level_byte(0.0), 0);
        assert_eq!(level_byte(f32::NAN), 0);
        assert_eq!(level_byte(-0.5), 0);
        assert_eq!(level_byte(0.001), 0);
        assert_eq!(level_byte(1.0), 255);
        assert_eq!(level_byte(2.0), 255);
        // -20 dBFS: two thirds of the way.
        assert_eq!(level_byte(0.1), 170);
    }
}
