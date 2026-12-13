//! Typed errors with stable codes; the text never contains a path.

use std::fmt;
use std::io;

/// Stable, machine-readable reason of a failure (the interface translates it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingErrorCode {
    /// The target file already exists and replacing was not requested.
    Exists,
    /// The system refused access to the folder or file.
    IoDenied,
    /// The folder does not exist.
    NotFound,
    /// No space left on the device.
    DiskFull,
    /// The sample rate is zero.
    InvalidSampleRate,
    /// The recording is too long for a WAV file (4 GiB limit).
    TooLong,
    /// The file name cannot be used on Windows: missing, reserved (`CON`,
    /// `NUL`, `COM1`...) or holding a forbidden character (`:` names an
    /// alternate data stream).
    InvalidName,
    /// Any other file system failure.
    Other,
}

impl RecordingErrorCode {
    /// The code as a string, stable across versions.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exists => "exists",
            Self::IoDenied => "io_denied",
            Self::NotFound => "not_found",
            Self::DiskFull => "disk_full",
            Self::InvalidSampleRate => "invalid_sample_rate",
            Self::TooLong => "too_long",
            Self::InvalidName => "invalid_name",
            Self::Other => "other",
        }
    }
}

/// A failed save. Carries only a code: no path, no system message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordingError {
    code: RecordingErrorCode,
}

impl RecordingError {
    pub(crate) fn new(code: RecordingErrorCode) -> Self {
        Self { code }
    }

    /// The reason of the failure.
    pub fn code(&self) -> RecordingErrorCode {
        self.code
    }
}

impl From<io::Error> for RecordingError {
    fn from(err: io::Error) -> Self {
        let code = match err.kind() {
            io::ErrorKind::AlreadyExists => RecordingErrorCode::Exists,
            io::ErrorKind::PermissionDenied => RecordingErrorCode::IoDenied,
            io::ErrorKind::NotFound => RecordingErrorCode::NotFound,
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
                RecordingErrorCode::DiskFull
            }
            _ => RecordingErrorCode::Other,
        };
        Self::new(code)
    }
}

impl fmt::Display for RecordingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "recording error: {}", self.code.as_str())
    }
}

impl std::error::Error for RecordingError {}
