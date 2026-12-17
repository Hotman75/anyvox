//! Tells a voice from the faint trace the other one leaves on its track.
//!
//! When one person speaks alone, separation leaves a quiet copy of them on
//! the other track. It must not be translated a second time: a track whose
//! recent level stays far below the other's is silenced.

use crate::audio::block::AudioBlock;
use crate::audio::level::Level;

/// Blocks looked back on (400 ms, over the gap between two syllables).
const RECENT_BLOCKS: usize = 40;

/// Share of the other track's recent level under which a track is only a
/// trace of it (-20 dB).
const TRACE_RATIO: f32 = 0.1;

/// Recent level of both tracks.
#[derive(Clone, Debug)]
pub struct Presence {
    recent: [[f32; RECENT_BLOCKS]; 2],
    next: usize,
}

impl Presence {
    /// Nothing heard yet.
    pub fn new() -> Self {
        Self {
            recent: [[0.0; RECENT_BLOCKS]; 2],
            next: 0,
        }
    }

    /// Takes the next block of both tracks into account and silences the one
    /// that is only a trace of the other.
    pub fn apply(&mut self, voices: &mut [AudioBlock; 2]) {
        for (recent, voice) in self.recent.iter_mut().zip(voices.iter()) {
            recent[self.next] = Level::measure(voice.samples()).rms;
        }
        self.next = (self.next + 1) % RECENT_BLOCKS;
        let [first, second] = self
            .recent
            .each_ref()
            .map(|levels| levels.iter().copied().fold(0.0, f32::max));
        if first < TRACE_RATIO * second {
            voices[0] = AudioBlock::silence();
        } else if second < TRACE_RATIO * first {
            voices[1] = AudioBlock::silence();
        }
    }
}

impl Default for Presence {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::format::BLOCK_SAMPLES;

    fn block(amplitude: f32) -> AudioBlock {
        AudioBlock::from_array([amplitude; BLOCK_SAMPLES])
    }

    #[test]
    fn a_faint_trace_is_silenced_on_either_track() {
        for trace in [0, 1] {
            let mut voices = [block(0.2), block(0.2)];
            voices[trace] = block(0.01);
            Presence::new().apply(&mut voices);
            assert_eq!(voices[trace], AudioBlock::silence());
            assert_eq!(voices[1 - trace], block(0.2));
        }
    }

    #[test]
    fn two_voices_are_kept_through_the_short_gaps_of_either() {
        let mut presence = Presence::new();
        for index in 0..200 {
            let quiet = index % 30 < 15;
            let second = block(if quiet { 0.002 } else { 0.06 });
            let mut voices = [block(0.2), second];
            presence.apply(&mut voices);
            if index >= 30 {
                assert_eq!(voices[1], second, "block {index}");
            }
        }
    }
}
