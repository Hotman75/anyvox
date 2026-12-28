//! The `setup` message, first and only once per connection.

use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::ports::translation::SessionConfig;
use serde_json::json;

/// `setup` for `model` and `session`. Both transcriptions are asked for:
/// they feed the on-screen text (the service counted the same tokens with
/// and without them, measured on 27/12/2026). Without a prebuilt voice,
/// `speechConfig` is left out so the service reproduces the speaker's
/// timbre.
pub(crate) fn setup_message(model: &str, session: &SessionConfig) -> String {
    let mut generation = json!({
        "responseModalities": ["AUDIO"],
        "translationConfig": {
            "targetLanguageCode": session.target_language.as_str(),
            "echoTargetLanguage": false
        }
    });
    if let VoiceChoice::Prebuilt(voice) = &session.voice {
        generation["speechConfig"] = json!({
            "voiceConfig": { "prebuiltVoiceConfig": { "voiceName": voice.as_str() } }
        });
    }
    json!({
        "setup": {
            "model": model,
            "generationConfig": generation,
            "inputAudioTranscription": {},
            "outputAudioTranscription": {}
        }
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::config::languages::LanguageCode;
    use anyvox_core::config::voices::VoiceName;
    use serde_json::Value;

    fn session(voice: VoiceChoice) -> SessionConfig {
        SessionConfig {
            target_language: LanguageCode::new("fr").unwrap(),
            voice,
        }
    }

    #[test]
    fn reproduced_voice_has_no_speech_config() {
        let value: Value = serde_json::from_str(&setup_message(
            "models/m",
            &session(VoiceChoice::Reproduced),
        ))
        .unwrap();
        assert_eq!(value["setup"]["model"], "models/m");
        let generation = &value["setup"]["generationConfig"];
        assert_eq!(generation["responseModalities"][0], "AUDIO");
        assert_eq!(generation["translationConfig"]["targetLanguageCode"], "fr");
        assert_eq!(generation["translationConfig"]["echoTargetLanguage"], false);
        assert!(generation.get("speechConfig").is_none());
    }

    #[test]
    fn both_transcriptions_are_asked_for() {
        let value: Value = serde_json::from_str(&setup_message(
            "models/m",
            &session(VoiceChoice::Reproduced),
        ))
        .unwrap();
        let setup = &value["setup"];
        assert_eq!(setup["inputAudioTranscription"], json!({}));
        assert_eq!(setup["outputAudioTranscription"], json!({}));
    }

    #[test]
    fn prebuilt_voice_is_named() {
        let voice = VoiceChoice::Prebuilt(VoiceName::new("SomeVoice").unwrap());
        let value: Value =
            serde_json::from_str(&setup_message("models/m", &session(voice))).unwrap();
        assert_eq!(
            value["setup"]["generationConfig"]["speechConfig"]["voiceConfig"]["prebuiltVoiceConfig"]
                ["voiceName"],
            "SomeVoice"
        );
    }
}
