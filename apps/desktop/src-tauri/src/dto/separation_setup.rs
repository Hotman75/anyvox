//! The download of what an option about the people heard needs, as the interface shows it.

use serde::Serialize;

use crate::separation_setup::{SetupStatus, VoiceOption};

/// Mirror of [`SetupStatus`], with the option it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparationSetupDto {
    /// The option downloaded for.
    pub option: VoiceOption,
    /// What there is to download, in bytes; `null` when nothing is offered.
    pub download_bytes: Option<u64>,
    /// Percentage there while downloading; `null` otherwise.
    pub progress: Option<u8>,
    /// Code of the last failure.
    pub error: Option<&'static str>,
}

impl SeparationSetupDto {
    /// Mirror of `status`, that of `option`.
    pub fn new(option: VoiceOption, status: &SetupStatus) -> Self {
        Self {
            option,
            download_bytes: status.download_bytes,
            progress: status.progress,
            error: status.error.map(|error| error.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::separation_setup::SeparationSetupError;

    #[test]
    fn sent_in_camel_case_with_the_error_as_a_code() {
        let status = SetupStatus {
            download_bytes: Some(37),
            progress: None,
            error: Some(SeparationSetupError::DiskFull),
        };
        assert_eq!(
            serde_json::to_value(SeparationSetupDto::new(
                VoiceOption::VoicePerPerson,
                &status
            ))
            .unwrap(),
            json!({ "option": "voicePerPerson", "downloadBytes": 37, "progress": null, "error": "separation_disk_full" })
        );
    }
}
