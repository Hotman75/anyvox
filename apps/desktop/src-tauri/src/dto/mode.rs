//! Engine mode and "try my voice" state, as stable camelCase names.

use anyvox_core::api::try_voice::{TryVoiceOutcome, TryVoicePhase, TryVoiceSnapshot};
use anyvox_core::config::mode::Mode;
use serde::{Deserialize, Serialize};

/// Use of the engine; one at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModeDto {
    /// Translation during a call.
    Call,
    /// "Try my voice": each sentence played back in the headphones.
    TryVoice,
    /// "Listen": an application translated into the headphones.
    Listen,
    /// "Speak": the user's voice translated to a device or a file.
    Speak,
}

impl From<Mode> for ModeDto {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Call => Self::Call,
            Mode::TryVoice => Self::TryVoice,
            Mode::Listen => Self::Listen,
            Mode::Speak => Self::Speak,
        }
    }
}

impl From<ModeDto> for Mode {
    fn from(mode: ModeDto) -> Self {
        match mode {
            ModeDto::Call => Self::Call,
            ModeDto::TryVoice => Self::TryVoice,
            ModeDto::Listen => Self::Listen,
            ModeDto::Speak => Self::Speak,
        }
    }
}

/// State of the "try my voice" mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TryVoiceDto {
    /// `idle`, `listening`, `translating` or `playing`.
    pub phase: &'static str,
    /// How the last try ended: `none`, `played`, `noSpeech` or
    /// `noTranslation`.
    pub outcome: &'static str,
    /// The sentence was cut for being too long.
    pub too_long: bool,
    /// Length limit of a sentence, in seconds; 0 outside the mode.
    pub max_sentence_secs: u32,
}

impl From<TryVoiceSnapshot> for TryVoiceDto {
    fn from(state: TryVoiceSnapshot) -> Self {
        let phase = match state.phase {
            TryVoicePhase::Idle => "idle",
            TryVoicePhase::Listening => "listening",
            TryVoicePhase::Translating => "translating",
            TryVoicePhase::Playing => "playing",
        };
        let outcome = match state.outcome {
            TryVoiceOutcome::None => "none",
            TryVoiceOutcome::Played => "played",
            TryVoiceOutcome::NoSpeech => "noSpeech",
            TryVoiceOutcome::NoTranslation => "noTranslation",
        };
        Self {
            phase,
            outcome,
            too_long: state.too_long,
            max_sentence_secs: state.max_sentence_secs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_are_stable() {
        assert_eq!(
            serde_json::to_value(ModeDto::TryVoice).unwrap(),
            json!("tryVoice")
        );
        let mode: ModeDto = serde_json::from_value(json!("call")).unwrap();
        assert_eq!(Mode::from(mode), Mode::Call);
        let mode: ModeDto = serde_json::from_value(json!("listen")).unwrap();
        assert_eq!(Mode::from(mode), Mode::Listen);
        let state = TryVoiceSnapshot {
            phase: TryVoicePhase::Playing,
            outcome: TryVoiceOutcome::NoSpeech,
            too_long: true,
            max_sentence_secs: 30,
        };
        assert_eq!(
            serde_json::to_value(TryVoiceDto::from(state)).unwrap(),
            json!({
                "phase": "playing",
                "outcome": "noSpeech",
                "tooLong": true,
                "maxSentenceSecs": 30
            })
        );
    }
}
