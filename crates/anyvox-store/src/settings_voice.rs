//! A voice as the settings file writes it.

use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::people::MAX_PEOPLE;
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

/// Voices of the people heard, as written: `null` where none was chosen.
pub(crate) fn people_voices_fields(
    voices: &[Option<VoiceChoice>; MAX_PEOPLE],
) -> Vec<Option<VoiceV1>> {
    voices
        .iter()
        .map(|voice| voice.as_ref().map(VoiceV1::from))
        .collect()
}

/// Reads them back: a missing or invalid one is not chosen, those beyond
/// the last person are ignored.
pub(crate) fn read_people_voices(voices: &[Option<VoiceV1>]) -> [Option<VoiceChoice>; MAX_PEOPLE] {
    std::array::from_fn(|person| match voices.get(person)?.as_ref()? {
        VoiceV1::Reproduced => Some(VoiceChoice::Reproduced),
        VoiceV1::Prebuilt { name } => VoiceName::new(name.clone()).map(VoiceChoice::Prebuilt),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_voices_are_read_one_by_one() {
        let name = |name: &str| Some(VoiceV1::Prebuilt { name: name.into() });
        let kore = VoiceChoice::Prebuilt(VoiceName::new("Kore").unwrap());
        assert_eq!(
            read_people_voices(&[name(" "), None, name("Kore")]),
            [None, None, Some(kore), None]
        );
        let many: Vec<_> = (0..9).map(|_| Some(VoiceV1::Reproduced)).collect();
        assert_eq!(
            read_people_voices(&many),
            [const { Some(VoiceChoice::Reproduced) }; MAX_PEOPLE]
        );
    }
}
