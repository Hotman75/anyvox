//! Why an update was not found, started or installed. Codes only.

/// Reason of a failed step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateError {
    /// The server did not answer, or not with the file.
    Unreachable,
    /// The file is not signed by Anyvox for the version announced.
    Untrusted,
    /// Anything else (disk, refused by Windows…).
    Failed,
    /// Translation runs, or a recording would be lost.
    Blocked,
    /// No update is offered.
    NoOffer,
    /// The update is already being downloaded or installed.
    Busy,
}

impl UpdateError {
    /// Every reason.
    pub const ALL: [Self; 6] = [
        Self::Unreachable,
        Self::Untrusted,
        Self::Failed,
        Self::Blocked,
        Self::NoOffer,
        Self::Busy,
    ];

    /// Stable identifier sent to the interface.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Unreachable => "update_unreachable",
            Self::Untrusted => "update_untrusted",
            Self::Failed => "update_failed",
            Self::Blocked => "update_blocked",
            Self::NoOffer => "update_no_offer",
            Self::Busy => "update_busy",
        }
    }
}
