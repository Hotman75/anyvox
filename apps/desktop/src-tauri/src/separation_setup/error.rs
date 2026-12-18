//! Why the files of "One voice per person" are not there. Codes only.

use anyvox_separation::install::InstallError;

/// Reason of a failed download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeparationSetupError {
    /// The files are not published.
    NotOffered,
    /// Already being downloaded.
    Busy,
    /// Microsoft's Visual C++ libraries are missing.
    NeedsVisualCpp,
    /// No answer, or cut halfway.
    Unreachable,
    /// Not the expected files.
    Untrusted,
    /// No room left on the disk.
    DiskFull,
    /// Anything else (refused by Windows…).
    Failed,
}

impl SeparationSetupError {
    /// Every reason.
    pub const ALL: [Self; 7] = [
        Self::NotOffered,
        Self::Busy,
        Self::NeedsVisualCpp,
        Self::Unreachable,
        Self::Untrusted,
        Self::DiskFull,
        Self::Failed,
    ];

    /// Stable identifier sent to the interface.
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotOffered => "separation_not_offered",
            Self::Busy => "separation_busy",
            Self::NeedsVisualCpp => "separation_needs_visual_cpp",
            Self::Unreachable => "separation_unreachable",
            Self::Untrusted => "separation_untrusted",
            Self::DiskFull => "separation_disk_full",
            Self::Failed => "separation_failed",
        }
    }

    /// `None` when the user gave up: not a failure.
    pub(super) const fn of(error: InstallError) -> Option<Self> {
        match error {
            InstallError::Unreachable => Some(Self::Unreachable),
            InstallError::Untrusted => Some(Self::Untrusted),
            InstallError::DiskFull => Some(Self::DiskFull),
            InstallError::NotWritten => Some(Self::Failed),
            InstallError::Cancelled => None,
        }
    }
}
