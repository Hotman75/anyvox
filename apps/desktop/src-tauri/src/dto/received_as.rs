//! How the user receives the others' words, as stable camelCase names.

use anyvox_core::config::received_as::ReceivedAs;
use serde::{Deserialize, Serialize};

/// How the translation of the others reaches the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReceivedAsDto {
    /// Heard only.
    Voice,
    /// Heard and read.
    VoiceAndText,
    /// Read only.
    Text,
}

impl From<ReceivedAs> for ReceivedAsDto {
    fn from(received: ReceivedAs) -> Self {
        match received {
            ReceivedAs::Voice => Self::Voice,
            ReceivedAs::VoiceAndText => Self::VoiceAndText,
            ReceivedAs::Text => Self::Text,
        }
    }
}

impl From<ReceivedAsDto> for ReceivedAs {
    fn from(received: ReceivedAsDto) -> Self {
        match received {
            ReceivedAsDto::Voice => Self::Voice,
            ReceivedAsDto::VoiceAndText => Self::VoiceAndText,
            ReceivedAsDto::Text => Self::Text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_are_stable_both_ways() {
        for (received, name) in [
            (ReceivedAs::Voice, "voice"),
            (ReceivedAs::VoiceAndText, "voiceAndText"),
            (ReceivedAs::Text, "text"),
        ] {
            let dto = ReceivedAsDto::from(received);
            assert_eq!(serde_json::to_value(dto).unwrap(), json!(name));
            let back: ReceivedAsDto = serde_json::from_value(json!(name)).unwrap();
            assert_eq!(ReceivedAs::from(back), received);
        }
        assert!(serde_json::from_value::<ReceivedAsDto>(json!("subtitles")).is_err());
    }
}
