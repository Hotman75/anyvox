//! Whether translation can start without the main window: the same
//! conditions that grey its start button, or make it ask something first.

use anyvox_core::api::snapshot::EngineSnapshot;
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::mode::Mode;

/// Whether the main window must be shown instead of starting: first use not
/// finished, no key, no languages, or only an application to listen to and
/// none that can be.
pub fn main_window(snapshot: &EngineSnapshot) -> bool {
    let settings = &snapshot.settings;
    !settings.onboarding_done
        || !snapshot.api_key_present
        || settings.languages.is_none()
        || nothing_to_hear(snapshot)
}

/// The voice is not translated, and no application can be listened to.
fn nothing_to_hear(snapshot: &EngineSnapshot) -> bool {
    let settings = &snapshot.settings;
    let has_app = match snapshot.mode {
        Mode::Listen => settings.listen_app.is_some(),
        // Starting from "try my voice" starts a call.
        Mode::Call | Mode::TryVoice if settings.call_scope == CallScope::Other => {
            settings.call_app.is_some()
        }
        _ => return false,
    };
    !has_app || !snapshot.devices.app_capture_supported
}

#[cfg(test)]
mod tests {
    use anyvox_core::config::languages::{LanguageCode, LanguagePair};

    use super::*;

    fn ready() -> EngineSnapshot {
        let mut snapshot = EngineSnapshot {
            api_key_present: true,
            ..EngineSnapshot::default()
        };
        snapshot.settings.onboarding_done = true;
        snapshot.settings.call_scope = CallScope::Both;
        snapshot.settings.languages = Some(LanguagePair {
            mine: LanguageCode::new("fr").unwrap(),
            theirs: LanguageCode::new("en").unwrap(),
        });
        snapshot.devices.app_capture_supported = true;
        snapshot
    }

    #[test]
    fn a_ready_call_starts_by_itself() {
        assert!(!main_window(&ready()));
    }

    #[test]
    fn what_is_missing_is_asked_in_the_window() {
        let cases: [fn(&mut EngineSnapshot); 3] = [
            |s| s.settings.onboarding_done = false,
            |s| s.api_key_present = false,
            |s| s.settings.languages = None,
        ];
        for (index, change) in cases.iter().enumerate() {
            let mut snapshot = ready();
            change(&mut snapshot);
            assert!(main_window(&snapshot), "case {index}");
        }
    }

    #[test]
    fn listening_needs_an_application() {
        for mode in [Mode::Call, Mode::TryVoice, Mode::Listen] {
            let mut snapshot = ready();
            snapshot.mode = mode;
            snapshot.settings.call_scope = CallScope::Other;
            assert!(main_window(&snapshot), "{mode:?}");
        }
        let mut speak = ready();
        speak.mode = Mode::Speak;
        speak.settings.call_scope = CallScope::Other;
        assert!(!main_window(&speak));
    }
}
