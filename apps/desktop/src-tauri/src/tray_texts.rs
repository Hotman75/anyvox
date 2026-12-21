//! Texts of the tray icon and its menu for a given state: the interface
//! language, the translation switch and the pause.

use crate::labels;

/// What the texts depend on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayState {
    /// Interface language; `None` follows the Windows display language.
    pub language: Option<String>,
    /// Whether translation is on.
    pub translating: bool,
    /// Whether translation is paused.
    pub paused: bool,
}

/// Texts shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayTexts {
    /// Tooltip of the icon.
    pub tooltip: String,
    /// Shows the main window.
    pub open: String,
    /// Starts or stops translation.
    pub toggle: String,
    /// Pauses or resumes translation.
    pub pause: String,
    /// Opens the settings.
    pub settings: String,
    /// Exits.
    pub quit: String,
}

impl TrayTexts {
    /// Texts for `state`.
    pub fn of(state: &TrayState) -> Self {
        let labels = labels::tray_labels(state.language.as_deref());
        Self {
            tooltip: labels.tooltip,
            open: labels.open,
            toggle: if state.translating {
                labels.stop
            } else {
                labels.start
            },
            pause: if state.paused {
                labels.resume
            } else {
                labels.pause
            },
            settings: labels.settings,
            quit: labels.quit,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(language: &str, translating: bool) -> TrayTexts {
        paused_texts(language, translating, false)
    }

    fn paused_texts(language: &str, translating: bool, paused: bool) -> TrayTexts {
        TrayTexts::of(&TrayState {
            language: Some(language.to_owned()),
            translating,
            paused,
        })
    }

    #[test]
    fn every_menu_text_follows_the_language() {
        let (english, french) = (texts("en", false), texts("fr", false));
        assert_ne!(english.open, french.open);
        assert_ne!(english.toggle, french.toggle);
        assert_ne!(english.pause, french.pause);
        assert_ne!(english.settings, french.settings);
        assert_ne!(english.quit, french.quit);
    }

    #[test]
    fn only_the_switch_text_follows_the_translation() {
        let (off, on) = (texts("fr", false), texts("fr", true));
        assert_ne!(off.toggle, on.toggle);
        let toggle = on.toggle.clone();
        assert_eq!(TrayTexts { toggle, ..off }, on);
    }

    #[test]
    fn only_the_pause_text_follows_the_pause() {
        let (running, paused) = (
            paused_texts("en", true, false),
            paused_texts("en", true, true),
        );
        assert_ne!(running.pause, paused.pause);
        let pause = paused.pause.clone();
        assert_eq!(TrayTexts { pause, ..running }, paused);
    }
}
