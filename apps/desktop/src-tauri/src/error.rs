//! Errors returned by the shell's commands: codes only, never text.

use anyvox_core::error::ErrorCode;
use serde::{Serialize, Serializer};

/// Why a command failed. Serialized as its code (a snake_case string), which
/// the interface maps to a translated message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellError {
    /// An error code from the core.
    Engine(ErrorCode),
    /// The interface sent a malformed value.
    InvalidArgument,
    /// The engine has stopped (the application is quitting).
    EngineStopped,
    /// The default browser could not be opened.
    BrowserUnavailable,
    /// The slot's key was deleted or replaced while a new one was being
    /// checked: the checked key is not stored.
    KeyChanged,
}

impl ShellError {
    /// Stable identifier sent to the interface.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Engine(code) => code.as_str(),
            Self::InvalidArgument => "invalid_argument",
            Self::EngineStopped => "engine_stopped",
            Self::BrowserUnavailable => "browser_unavailable",
            Self::KeyChanged => "api_key_changed",
        }
    }
}

impl From<ErrorCode> for ShellError {
    fn from(code: ErrorCode) -> Self {
        Self::Engine(code)
    }
}

impl Serialize for ShellError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_codes_do_not_clash_with_core_codes() {
        for own in [
            ShellError::InvalidArgument,
            ShellError::EngineStopped,
            ShellError::BrowserUnavailable,
            ShellError::KeyChanged,
        ] {
            assert!(
                ErrorCode::ALL
                    .iter()
                    .all(|code| code.as_str() != own.code())
            );
        }
    }

    #[test]
    fn serializes_as_its_code() {
        let json = serde_json::to_string(&ShellError::Engine(ErrorCode::ApiKeyRejected)).unwrap();
        assert_eq!(json, "\"api_key_rejected\"");
    }
}
