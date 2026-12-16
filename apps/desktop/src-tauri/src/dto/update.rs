//! The application's update, as the interface shows it.

use serde::Serialize;

use crate::updates::{UpdateStage, UpdateStatus};

/// Where the update stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateStageDto {
    /// Nothing newer known.
    None,
    /// Waiting for the user's choice.
    Available,
    /// Being downloaded.
    Downloading,
    /// The application is about to close and start again.
    Installing,
}

/// Mirror of [`UpdateStatus`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatusDto {
    /// Whether this copy can be updated (put there by the installer).
    pub supported: bool,
    /// Where it stands.
    pub stage: UpdateStageDto,
    /// Version offered.
    pub version: Option<String>,
    /// Percentage downloaded, when known.
    pub progress: Option<u8>,
    /// Put off by the user until the next start, or a newer version.
    pub postponed: bool,
    /// Code of the last failure.
    pub error: Option<&'static str>,
}

impl From<&UpdateStatus> for UpdateStatusDto {
    fn from(status: &UpdateStatus) -> Self {
        Self {
            supported: status.supported,
            stage: match status.stage {
                UpdateStage::None => UpdateStageDto::None,
                UpdateStage::Available => UpdateStageDto::Available,
                UpdateStage::Downloading => UpdateStageDto::Downloading,
                UpdateStage::Installing => UpdateStageDto::Installing,
            },
            version: status.version.clone(),
            progress: status.progress,
            postponed: status.postponed,
            error: status.error.map(|error| error.code()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::updates::UpdateError;

    #[test]
    fn sent_in_camel_case_with_the_error_as_a_code() {
        let status = UpdateStatus {
            supported: true,
            stage: UpdateStage::Available,
            version: Some("0.2.0".to_owned()),
            error: Some(UpdateError::Untrusted),
            ..UpdateStatus::default()
        };
        assert_eq!(
            serde_json::to_value(UpdateStatusDto::from(&status)).unwrap(),
            json!({
                "supported": true,
                "stage": "available",
                "version": "0.2.0",
                "progress": null,
                "postponed": false,
                "error": "update_untrusted",
            })
        );
    }
}
