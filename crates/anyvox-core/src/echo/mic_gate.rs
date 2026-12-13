//! Speaker mode: the microphone hears the translation of the other side
//! played on the loudspeakers. While that translation plays, and for
//! [`HANGOVER_BLOCKS`] after (room echo, device delay), the microphone is
//! closed to the session: its blocks are replaced with silence. With
//! headphones (speaker mode off) the gate never closes.

use crate::echo::envelope::EchoEnvelope;

/// How long the microphone stays closed after the last audible block of
/// the translation played (500 ms).
pub const HANGOVER_BLOCKS: usize = 50;

/// Microphone gate of the outbound direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MicGate {
    speaker_mode: bool,
}

impl MicGate {
    /// A gate, closing only in speaker mode.
    pub fn new(speaker_mode: bool) -> Self {
        Self { speaker_mode }
    }

    /// Switches speaker mode on or off.
    pub fn set_speaker_mode(&mut self, on: bool) {
        self.speaker_mode = on;
    }

    /// Whether speaker mode is on.
    pub fn speaker_mode(&self) -> bool {
        self.speaker_mode
    }

    /// Whether the microphone is closed now, given what the inbound
    /// direction `played`.
    pub fn is_closed(&self, played: &EchoEnvelope) -> bool {
        self.speaker_mode && played.audible_within(HANGOVER_BLOCKS + 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closes_during_playback_and_hangover_in_speaker_mode_only() {
        let mut played = EchoEnvelope::new(0.01);
        let mut gate = MicGate::new(false);
        played.push(0.5);
        assert!(!gate.is_closed(&played), "headphones");
        gate.set_speaker_mode(true);
        assert!(gate.is_closed(&played));
        for _ in 0..HANGOVER_BLOCKS {
            played.push(0.0);
        }
        assert!(gate.is_closed(&played), "hangover");
        played.push(0.0);
        assert!(!gate.is_closed(&played));
    }
}
