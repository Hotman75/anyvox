//! Mode the application starts in.

use anyvox_core::config::start_mode::StartMode;
use serde::{Deserialize, Serialize};

/// Mode chosen for the next starts ("try my voice" is not one of them).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartModeDto {
    /// Two-way call.
    Call,
    /// Translation of an application's sound.
    Listen,
    /// Translation of the user's voice on a device or to a file.
    Speak,
}

impl From<StartMode> for StartModeDto {
    fn from(mode: StartMode) -> Self {
        match mode {
            StartMode::Call => Self::Call,
            StartMode::Listen => Self::Listen,
            StartMode::Speak => Self::Speak,
        }
    }
}

impl From<StartModeDto> for StartMode {
    fn from(mode: StartModeDto) -> Self {
        match mode {
            StartModeDto::Call => Self::Call,
            StartModeDto::Listen => Self::Listen,
            StartModeDto::Speak => Self::Speak,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json};

    #[test]
    fn names_match_the_modes_and_exclude_try_my_voice() {
        let listen: StartModeDto = from_value(json!("listen")).unwrap();
        assert_eq!(StartMode::from(listen), StartMode::Listen);
        assert!(from_value::<StartModeDto>(json!("tryVoice")).is_err());
    }
}
