//! Which window started "try my voice": closing that window, and only that
//! one, takes the engine back to the call mode (the microphone must not stay
//! open behind a window that is gone, nor be cut under one still showing it).
//! Knows no Tauri type: windows are named by their label.

use std::sync::Mutex;

use crate::dto::mode::ModeDto;

/// Label of the window whose "try my voice" is running, if any.
#[derive(Debug, Default)]
pub struct TryVoiceOwner {
    owner: Mutex<Option<String>>,
}

impl TryVoiceOwner {
    /// No window owns "try my voice".
    pub fn new() -> Self {
        Self::default()
    }

    /// `window` asked for `mode`: it owns "try my voice" from now on, or
    /// nobody does once a window asks for another mode.
    pub fn asked(&self, window: &str, mode: ModeDto) {
        let mut owner = self.lock();
        *owner = match mode {
            ModeDto::TryVoice => Some(window.to_owned()),
            ModeDto::Call | ModeDto::Listen | ModeDto::Speak => None,
        };
    }

    /// `window` was closed: `true` if it owned "try my voice", which must
    /// then stop (it is forgotten either way).
    pub fn closed(&self, window: &str) -> bool {
        let mut owner = self.lock();
        if owner.as_deref() == Some(window) {
            *owner = None;
            true
        } else {
            false
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<String>> {
        // A label is replaced whole: a panic elsewhere cannot leave it torn.
        self.owner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_owns_it_at_first() {
        let owner = TryVoiceOwner::new();
        assert!(!owner.closed("main"));
        assert!(!owner.closed("settings"));
    }

    #[test]
    fn only_the_window_that_started_it_stops_it() {
        let owner = TryVoiceOwner::new();
        owner.asked("main", ModeDto::TryVoice);
        assert!(!owner.closed("settings"));
        assert!(owner.closed("main"));
        // Forgotten once stopped.
        assert!(!owner.closed("main"));
    }

    #[test]
    fn the_last_window_to_start_it_owns_it() {
        let owner = TryVoiceOwner::new();
        owner.asked("main", ModeDto::TryVoice);
        owner.asked("settings", ModeDto::TryVoice);
        assert!(!owner.closed("main"));
        assert!(owner.closed("settings"));
    }

    #[test]
    fn asking_for_the_call_mode_releases_it() {
        let owner = TryVoiceOwner::new();
        owner.asked("settings", ModeDto::TryVoice);
        owner.asked("main", ModeDto::Call);
        assert!(!owner.closed("settings"));
    }
}
