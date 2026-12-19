//! A voice as the settings file writes it.

use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use serde::{Deserialize, Serialize};

/// The user's own voice reproduced, or one of the service's.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum VoiceV1 {
    Reproduced,
    Prebuilt { name: String },
}

impl From<&VoiceChoice> for VoiceV1 {
    fn from(voice: &VoiceChoice) -> Self {
        match voice {
            VoiceChoice::Reproduced => Self::Reproduced,
            VoiceChoice::Prebuilt(name) => Self::Prebuilt {
                name: name.as_str().to_owned(),
            },
        }
    }
}

impl VoiceV1 {
    /// The core's voice; an invalid name becomes the default.
    pub(crate) fn to_choice(&self) -> VoiceChoice {
        match self {
            Self::Reproduced => VoiceChoice::Reproduced,
            Self::Prebuilt { name } => VoiceName::new(name.clone())
                .map_or_else(VoiceChoice::default, VoiceChoice::Prebuilt),
        }
    }
}
