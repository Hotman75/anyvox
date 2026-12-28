//! How the user receives the other person's translation.

/// Voice, text or both. The user's own translated voice is not concerned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReceivedAs {
    /// Spoken, over the original.
    #[default]
    Voice,
    /// Spoken, and written on screen.
    VoiceAndText,
    /// Written only: nothing is spoken and the original keeps its level.
    Text,
}

impl ReceivedAs {
    /// Whether the translated voice is played.
    pub fn is_spoken(self) -> bool {
        self != Self::Text
    }

    /// Whether the translation is written on screen.
    pub fn is_written(self) -> bool {
        self != Self::Voice
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_text_alone_is_silent() {
        assert!(ReceivedAs::default().is_spoken());
        assert!(ReceivedAs::VoiceAndText.is_spoken());
        assert!(!ReceivedAs::Text.is_spoken());
    }

    #[test]
    fn only_voice_alone_is_not_written() {
        assert!(!ReceivedAs::default().is_written());
        assert!(ReceivedAs::VoiceAndText.is_written());
        assert!(ReceivedAs::Text.is_written());
    }
}
