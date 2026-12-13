//! Output and playback of the "speak" mode, as stable camelCase names.

use anyvox_core::config::speak::{SpeakOutput, SpeakPlayback};
use anyvox_core::ports::devices::DeviceId;
use serde::{Deserialize, Serialize};

/// Where the "speak" mode's translation goes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SpeakOutputDto {
    /// A playback device; `null` follows the Windows default.
    #[serde(rename_all = "camelCase")]
    Device {
        /// Device identifier, or `null` for the Windows default.
        device_id: Option<String>,
    },
    /// Kept in memory, then saved as a file once translation stops.
    File,
}

impl From<&SpeakOutput> for SpeakOutputDto {
    fn from(output: &SpeakOutput) -> Self {
        match output {
            SpeakOutput::Device(id) => Self::Device {
                device_id: id.as_ref().map(|id| id.as_str().to_owned()),
            },
            SpeakOutput::File => Self::File,
        }
    }
}

impl SpeakOutputDto {
    /// The engine's value; an empty device identifier is refused (`None`).
    pub fn into_core(self) -> Option<SpeakOutput> {
        match self {
            Self::Device {
                device_id: Some(id),
            } if id.trim().is_empty() => None,
            Self::Device { device_id } => Some(SpeakOutput::Device(device_id.map(DeviceId::new))),
            Self::File => Some(SpeakOutput::File),
        }
    }
}

/// How the "speak" mode plays on a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SpeakPlaybackDto {
    /// As it arrives.
    Continuous,
    /// Each sentence once it is over.
    BySentence,
}

impl From<SpeakPlayback> for SpeakPlaybackDto {
    fn from(playback: SpeakPlayback) -> Self {
        match playback {
            SpeakPlayback::Continuous => Self::Continuous,
            SpeakPlayback::BySentence => Self::BySentence,
        }
    }
}

impl From<SpeakPlaybackDto> for SpeakPlayback {
    fn from(playback: SpeakPlaybackDto) -> Self {
        match playback {
            SpeakPlaybackDto::Continuous => Self::Continuous,
            SpeakPlaybackDto::BySentence => Self::BySentence,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn output_is_tagged_both_ways() {
        let device: SpeakOutputDto =
            serde_json::from_value(json!({ "kind": "device", "deviceId": "spk" })).unwrap();
        assert_eq!(
            device.into_core(),
            Some(SpeakOutput::Device(Some(DeviceId::new("spk"))))
        );
        let default: SpeakOutputDto =
            serde_json::from_value(json!({ "kind": "device", "deviceId": null })).unwrap();
        assert_eq!(default.into_core(), Some(SpeakOutput::Device(None)));
        assert_eq!(
            serde_json::to_value(SpeakOutputDto::from(&SpeakOutput::File)).unwrap(),
            json!({ "kind": "file" })
        );
        assert_eq!(
            serde_json::to_value(SpeakOutputDto::from(&SpeakOutput::Device(None))).unwrap(),
            json!({ "kind": "device", "deviceId": null })
        );
    }

    #[test]
    fn an_empty_device_is_refused() {
        let blank = SpeakOutputDto::Device {
            device_id: Some(" ".to_owned()),
        };
        assert_eq!(blank.into_core(), None);
    }

    #[test]
    fn playback_names_are_camel_case() {
        assert_eq!(
            serde_json::to_value(SpeakPlaybackDto::BySentence).unwrap(),
            json!("bySentence")
        );
        let continuous: SpeakPlaybackDto = serde_json::from_value(json!("continuous")).unwrap();
        assert_eq!(SpeakPlayback::from(continuous), SpeakPlayback::Continuous);
    }
}
