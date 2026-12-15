//! A prebuilt voice, as the voice picker shows it.

use anyvox_core::config::voice_info::VoiceInfo;
use serde::Serialize;

/// Mirror of [`VoiceInfo`]; what the service does not say is `null`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfoDto {
    /// Name to choose the voice by.
    pub name: String,
    /// Name to show instead.
    pub display_name: Option<String>,
    /// Main language.
    pub language_code: Option<String>,
    /// Accent, in the service's words.
    pub accent: Option<String>,
    /// Gender, in the service's words.
    pub gender: Option<String>,
    /// Pitch, in the service's words.
    pub pitch: Option<String>,
    /// Description, in the service's words.
    pub description: Option<String>,
}

impl From<&VoiceInfo> for VoiceInfoDto {
    fn from(voice: &VoiceInfo) -> Self {
        Self {
            name: voice.name.as_str().to_owned(),
            display_name: voice.display_name.clone(),
            language_code: voice.language_code.clone(),
            accent: voice.accent.clone(),
            gender: voice.gender.clone(),
            pitch: voice.pitch.clone(),
            description: voice.description.clone(),
        }
    }
}
