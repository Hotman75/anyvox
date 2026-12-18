//! Why the cable was not installed.

/// Codes the interface maps to a translated message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CableError {
    /// This copy of Anyvox was built without VB-Audio's package.
    NotShipped,
    /// The package is not the one Anyvox was built with: never run.
    Untrusted,
    /// The user refused Windows' permission request.
    Declined,
    /// The setup program reported no failure, yet the cable is not there.
    NotInstalled,
    /// The setup program is already running.
    Busy,
    /// Anyvox is about to close for an update.
    Closing,
    /// The setup program could not be run, or failed.
    Failed,
}

impl CableError {
    /// Every error, for the tests that check their texts.
    pub const ALL: [Self; 7] = [
        Self::NotShipped,
        Self::Untrusted,
        Self::Declined,
        Self::NotInstalled,
        Self::Busy,
        Self::Closing,
        Self::Failed,
    ];

    /// Stable identifier sent to the interface.
    pub const fn code(self) -> &'static str {
        match self {
            Self::NotShipped => "cable_not_shipped",
            Self::Untrusted => "cable_untrusted",
            Self::Declined => "cable_declined",
            Self::NotInstalled => "cable_not_installed",
            Self::Busy => "cable_busy",
            Self::Closing => "cable_closing",
            Self::Failed => "cable_failed",
        }
    }
}
