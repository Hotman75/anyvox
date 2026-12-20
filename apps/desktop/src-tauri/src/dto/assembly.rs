//! The chains the current mode runs (voice, listening), as the interface
//! sees them.

use anyvox_core::api::assembly::{
    Assembly, ListenSetup, MicClosing, OriginalVoice, VoiceOutput, VoicePlayback, VoiceSetup,
};
use serde::Serialize;

/// Where the voice chain plays the translation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum VoiceOutputDto {
    /// The virtual cable (heard by the call as a microphone).
    Cable,
    /// A playback device; `null` follows the Windows default.
    #[serde(rename_all = "camelCase")]
    Device {
        /// Device identifier, or `null` for the Windows default.
        device_id: Option<String>,
    },
    /// Kept in memory for a file.
    Memory,
}

impl From<&VoiceOutput> for VoiceOutputDto {
    fn from(output: &VoiceOutput) -> Self {
        match output {
            VoiceOutput::Cable => Self::Cable,
            VoiceOutput::Device(id) => Self::Device {
                device_id: id.as_ref().map(|id| id.as_str().to_owned()),
            },
            VoiceOutput::Memory => Self::Memory,
        }
    }
}

/// The voice chain: the microphone to an output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSetupDto {
    /// Where the translation plays.
    pub output: VoiceOutputDto,
    /// `continuous`, `bySentence` or `onRequest`.
    pub playback: &'static str,
    /// `pass` (the original voice plays until the translation takes over)
    /// or `mute`.
    pub original: &'static str,
    /// When the microphone is closed: `never`, `whileListenPlays` or
    /// `whileOwnOutputPlays`.
    pub mic_closing: &'static str,
    /// Translates as long as the mode lasts, without the global switch.
    pub always_on: bool,
}

impl From<&VoiceSetup> for VoiceSetupDto {
    fn from(voice: &VoiceSetup) -> Self {
        Self {
            output: (&voice.output).into(),
            playback: match voice.playback {
                VoicePlayback::Continuous => "continuous",
                VoicePlayback::BySentence => "bySentence",
                VoicePlayback::OnRequest => "onRequest",
            },
            original: match voice.original {
                OriginalVoice::Pass => "pass",
                OriginalVoice::Mute => "mute",
            },
            mic_closing: match voice.mic_closing {
                MicClosing::Never => "never",
                MicClosing::WhileListenPlays => "whileListenPlays",
                MicClosing::WhileOwnOutputPlays => "whileOwnOutputPlays",
            },
            always_on: voice.always_on,
        }
    }
}

/// The listening chain: an application to the headphones.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenSetupDto {
    /// Application listened to; `null` until one is chosen.
    pub app: Option<String>,
    /// Whether the application is lowered while its translation plays.
    pub voice_over: bool,
}

impl From<&ListenSetup> for ListenSetupDto {
    fn from(listen: &ListenSetup) -> Self {
        Self {
            app: listen.app.as_ref().map(|id| id.as_str().to_owned()),
            voice_over: listen.voice_over,
        }
    }
}

/// Both chains of the current mode; `null` where the mode does not run one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssemblyDto {
    /// The voice chain.
    pub voice: Option<VoiceSetupDto>,
    /// The listening chain.
    pub listen: Option<ListenSetupDto>,
}

impl From<&Assembly> for AssemblyDto {
    fn from(assembly: &Assembly) -> Self {
        Self {
            voice: assembly.voice.as_ref().map(Into::into),
            listen: assembly.listen.as_ref().map(Into::into),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::ports::app_audio::AppId;
    use serde_json::json;

    #[test]
    fn a_call_with_both_chains_is_named_in_camel_case() {
        let assembly = Assembly {
            voice: Some(VoiceSetup {
                output: VoiceOutput::Cable,
                playback: VoicePlayback::Continuous,
                original: OriginalVoice::Pass,
                mic_closing: MicClosing::WhileListenPlays,
                always_on: false,
            }),
            listen: Some(ListenSetup {
                app: Some(AppId::new("meet")),
                voice_over: true,
            }),
        };
        assert_eq!(
            serde_json::to_value(AssemblyDto::from(&assembly)).unwrap(),
            json!({
                "voice": {
                    "output": { "kind": "cable" },
                    "playback": "continuous",
                    "original": "pass",
                    "micClosing": "whileListenPlays",
                    "alwaysOn": false
                },
                "listen": { "app": "meet", "voiceOver": true }
            })
        );
    }

    #[test]
    fn absent_chains_are_null() {
        let speak = Assembly {
            voice: Some(VoiceSetup {
                output: VoiceOutput::Device(None),
                playback: VoicePlayback::BySentence,
                original: OriginalVoice::Mute,
                mic_closing: MicClosing::WhileOwnOutputPlays,
                always_on: false,
            }),
            listen: None,
        };
        let json = serde_json::to_value(AssemblyDto::from(&speak)).unwrap();
        assert_eq!(json["listen"], json!(null));
        assert_eq!(
            json["voice"]["output"],
            json!({ "kind": "device", "deviceId": null })
        );
        assert_eq!(
            serde_json::to_value(AssemblyDto::from(&Assembly::default())).unwrap(),
            json!({ "voice": null, "listen": null })
        );
    }
}
