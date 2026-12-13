//! Microphone gate of the voice chain: while a translation plays on
//! loudspeakers the microphone hears it, so while it plays, and for
//! [`HANGOVER_BLOCKS`] after (room echo, device delay), the microphone is
//! closed to the session: its blocks are replaced with silence.
//!
//! - Speaker mode (a call): the other side's translation, played by the
//!   listening chain.
//! - Echo guard (the "speak" mode): the voice chain's own translation,
//!   played on a device (hypothesis H35: speech during it is lost).
//!
//! With headphones the gate never closes.

use crate::echo::envelope::EchoEnvelope;

/// How long the microphone stays closed after the last audible block of
/// the translation played (500 ms).
pub const HANGOVER_BLOCKS: usize = 50;

/// Whose playback closes the microphone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GateMode {
    /// Never closes (headphones).
    #[default]
    Open,
    /// Closes while the other chain's translation plays (speaker mode).
    OtherPlays,
    /// Closes while the voice chain's own translation plays (echo guard).
    OwnPlays,
}

/// Microphone gate of the outbound direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MicGate {
    mode: GateMode,
}

impl MicGate {
    /// A gate, closing only in speaker mode.
    pub fn new(speaker_mode: bool) -> Self {
        let mut gate = Self::default();
        gate.set_speaker_mode(speaker_mode);
        gate
    }

    /// Switches speaker mode on or off.
    pub fn set_speaker_mode(&mut self, on: bool) {
        self.mode = if on {
            GateMode::OtherPlays
        } else {
            GateMode::Open
        };
    }

    /// Whether speaker mode is on.
    pub fn speaker_mode(&self) -> bool {
        self.mode == GateMode::OtherPlays
    }

    /// Sets whose playback closes the microphone.
    pub fn set_mode(&mut self, mode: GateMode) {
        self.mode = mode;
    }

    /// Whose playback closes the microphone.
    pub fn mode(&self) -> GateMode {
        self.mode
    }

    /// Whether the microphone is closed now, given what the other
    /// direction (`other_played`) and the voice chain itself (`own_played`)
    /// played.
    pub fn is_closed_by(&self, other_played: &EchoEnvelope, own_played: &EchoEnvelope) -> bool {
        match self.mode {
            GateMode::Open => false,
            GateMode::OtherPlays => other_played.audible_within(HANGOVER_BLOCKS + 1),
            GateMode::OwnPlays => own_played.audible_within(HANGOVER_BLOCKS + 1),
        }
    }

    /// Whether the microphone is closed now, given what the inbound
    /// direction `played` (speaker mode only).
    pub fn is_closed(&self, played: &EchoEnvelope) -> bool {
        self.mode == GateMode::OtherPlays && played.audible_within(HANGOVER_BLOCKS + 1)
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

    #[test]
    fn echo_guard_closes_on_its_own_playback_only() {
        let mut own = EchoEnvelope::new(0.01);
        let mut other = EchoEnvelope::new(0.01);
        let mut gate = MicGate::default();
        gate.set_mode(GateMode::OwnPlays);
        other.push(0.5);
        assert!(!gate.is_closed_by(&other, &own), "the other chain");
        own.push(0.5);
        assert!(gate.is_closed_by(&other, &own));
        for _ in 0..=HANGOVER_BLOCKS {
            own.push(0.0);
        }
        assert!(!gate.is_closed_by(&other, &own), "after the hangover");
        assert!(!gate.speaker_mode());
    }
}
