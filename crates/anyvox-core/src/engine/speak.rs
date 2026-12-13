//! Settings of the "speak" mode: its output (a device, or memory for a
//! file), its playback and its echo guard. Output and playback are locked
//! while the mode translates (`live_lock.rs`); changed otherwise while the
//! mode is on, the voice chain moves at once.

use crate::config::mode::Mode;
use crate::config::speak::{SpeakOutput, SpeakPlayback};
use crate::engine::engine::Engine;

impl Engine {
    pub(super) fn set_speak_output(&mut self, output: SpeakOutput) {
        let same = output == self.snapshot.settings.speak_output;
        if self.unlocked(Mode::Speak, same) && self.edit_settings(|s| s.speak_output = output) {
            self.reenter_speak();
        }
    }

    pub(super) fn set_speak_playback(&mut self, playback: SpeakPlayback) {
        let same = playback == self.snapshot.settings.speak_playback;
        if self.unlocked(Mode::Speak, same) && self.edit_settings(|s| s.speak_playback = playback) {
            self.reenter_speak();
        }
    }

    pub(super) fn set_speak_echo_guard(&mut self, on: bool) {
        if self.edit_settings(|s| s.speak_echo_guard = on) {
            self.apply_mic_closing();
        }
    }

    /// Applies the new output or playback when the "speak" mode is on.
    fn reenter_speak(&mut self) {
        if self.snapshot.mode == Mode::Speak {
            self.reenter_assembly();
        }
    }
}
