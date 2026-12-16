//! When installing (which closes the application) has to wait.

use anyvox_core::api::recording::RecordingState;
use anyvox_core::api::snapshot::EngineSnapshot;
use anyvox_core::config::mode::Mode;

/// Whether closing now would cut a translation or lose a recording.
pub fn is_blocked(snapshot: &EngineSnapshot) -> bool {
    snapshot.translation_enabled
        || snapshot.mode == Mode::TryVoice
        || snapshot.recording.saving
        || snapshot.recording.state != RecordingState::Empty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idle_application_can_be_updated() {
        assert!(!is_blocked(&EngineSnapshot::default()));
    }

    #[test]
    fn translation_and_trying_one_s_voice_block() {
        let translating = EngineSnapshot {
            translation_enabled: true,
            ..EngineSnapshot::default()
        };
        let trying = EngineSnapshot {
            mode: Mode::TryVoice,
            ..EngineSnapshot::default()
        };
        assert!(is_blocked(&translating) && is_blocked(&trying));
    }

    #[test]
    fn a_recording_blocks_until_saved_or_discarded() {
        let mut snapshot = EngineSnapshot::default();
        for state in [RecordingState::Recording, RecordingState::Ready] {
            snapshot.recording.state = state;
            assert!(is_blocked(&snapshot));
        }
        snapshot.recording.state = RecordingState::Empty;
        snapshot.recording.saving = true;
        assert!(is_blocked(&snapshot));
    }
}
