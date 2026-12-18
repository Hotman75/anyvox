//! The download of what a voice for each person needs, as the interface
//! shows it.

use serde::Serialize;

use crate::separation_setup::SetupStatus;

/// Mirror of [`SetupStatus`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeparationSetupDto {
    /// What there is to download, in bytes; `null` when nothing is offered.
    pub download_bytes: Option<u64>,
    /// Percentage there while downloading; `null` otherwise.
    pub progress: Option<u8>,
    /// Code of the last failure.
    pub error: Option<&'static str>,
}

impl From<&SetupStatus> for SeparationSetupDto {
    fn from(status: &SetupStatus) -> Self {
        Self {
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
            serde_json::to_value(SeparationSetupDto::from(&status)).unwrap(),
            json!({ "downloadBytes": 37, "progress": null, "error": "separation_disk_full" })
        );
    }
}
