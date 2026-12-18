//! Errors returned by the shell's commands: codes only, never text.

use anyvox_core::error::ErrorCode;
use anyvox_recording::{RecordingError, RecordingErrorCode};
use serde::{Serialize, Serializer};

use crate::cable_setup::CableError;
use crate::separation_setup::SeparationSetupError;
use crate::updates::UpdateError;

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
    /// The recording file could not be written (the recording is kept).
    RecordingWrite(RecordingErrorCode),
    /// A recording is already being saved.
    RecordingBusy,
    /// The folder of the last recording could not be opened.
    FolderUnavailable,
    /// Not a key combination, or one that is typed with.
    ShortcutInvalid,
    /// Another application holds this key combination.
    ShortcutTaken,
    /// Windows refused the key combination for another reason.
    ShortcutUnavailable,
    /// The application's update was not started.
    Update(UpdateError),
    /// The virtual cable was not installed.
    Cable(CableError),
    /// What telling people apart needs was not downloaded.
    Separation(SeparationSetupError),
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
            Self::RecordingWrite(code) => match code {
                RecordingErrorCode::Exists => "recording_exists",
                RecordingErrorCode::IoDenied => "recording_access_denied",
                RecordingErrorCode::NotFound => "recording_folder_missing",
                RecordingErrorCode::DiskFull => "recording_disk_full",
                RecordingErrorCode::TooLong => "recording_too_long",
                RecordingErrorCode::InvalidName => "recording_invalid_name",
                RecordingErrorCode::InvalidSampleRate | RecordingErrorCode::Other => {
                    "recording_write_failed"
                }
            },
            Self::RecordingBusy => "recording_busy",
            Self::FolderUnavailable => "folder_unavailable",
            Self::ShortcutInvalid => "shortcut_invalid",
            Self::ShortcutTaken => "shortcut_taken",
            Self::ShortcutUnavailable => "shortcut_unavailable",
            Self::Update(error) => error.code(),
            Self::Cable(error) => error.code(),
            Self::Separation(error) => error.code(),
        }
    }
}

impl From<ErrorCode> for ShellError {
    fn from(code: ErrorCode) -> Self {
        Self::Engine(code)
    }
}

impl From<RecordingError> for ShellError {
    fn from(error: RecordingError) -> Self {
        Self::RecordingWrite(error.code())
    }
}

impl From<UpdateError> for ShellError {
    fn from(error: UpdateError) -> Self {
        Self::Update(error)
    }
}

impl From<CableError> for ShellError {
    fn from(error: CableError) -> Self {
        Self::Cable(error)
    }
}

impl From<SeparationSetupError> for ShellError {
    fn from(error: SeparationSetupError) -> Self {
        Self::Separation(error)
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
            ShellError::RecordingBusy,
            ShellError::FolderUnavailable,
            ShellError::ShortcutInvalid,
            ShellError::ShortcutTaken,
            ShellError::ShortcutUnavailable,
            ShellError::RecordingWrite(RecordingErrorCode::Exists),
            ShellError::RecordingWrite(RecordingErrorCode::IoDenied),
            ShellError::RecordingWrite(RecordingErrorCode::NotFound),
            ShellError::RecordingWrite(RecordingErrorCode::DiskFull),
            ShellError::RecordingWrite(RecordingErrorCode::TooLong),
            ShellError::RecordingWrite(RecordingErrorCode::InvalidName),
            ShellError::RecordingWrite(RecordingErrorCode::Other),
        ]
        .into_iter()
        .chain(UpdateError::ALL.map(ShellError::Update))
        .chain(CableError::ALL.map(ShellError::Cable))
        .chain(SeparationSetupError::ALL.map(ShellError::Separation))
        {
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
