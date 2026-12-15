//! What the service says about one of its voices.

use super::voices::VoiceName;

/// A prebuilt voice and its description. Only the name is certain: every
/// other field is absent when the service does not give it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceInfo {
    /// Name the service expects when the voice is requested.
    pub name: VoiceName,
    /// Name to show instead of [`VoiceInfo::name`].
    pub display_name: Option<String>,
    /// Main language of the voice.
    pub language_code: Option<String>,
    /// Accent, in the service's words.
    pub accent: Option<String>,
    /// Gender, in the service's words.
    pub gender: Option<String>,
    /// Pitch, in the service's words.
    pub pitch: Option<String>,
    /// Free description, in the service's words.
    pub description: Option<String>,
}

impl VoiceInfo {
    /// A voice known by its name only.
    pub fn named(name: VoiceName) -> Self {
        Self {
            name,
            display_name: None,
            language_code: None,
            accent: None,
            gender: None,
            pitch: None,
            description: None,
        }
    }
}
