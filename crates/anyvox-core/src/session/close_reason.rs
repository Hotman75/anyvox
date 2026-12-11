//! Classified reason for the end of a translation session.
//!
//! Adapters classify transport and server closures into a [`CloseReason`];
//! the raw server reason never reaches the core or the interface.

use crate::error::ErrorCode;
use crate::session::state::BlockCause;

/// Why a translation session ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CloseReason {
    /// Closed by the service for client inactivity.
    Inactivity,
    /// Closed at the end of the session lifetime (after or without `goAway`).
    Deadline,
    /// No API key was found in the credential store when opening.
    KeyMissing,
    /// API key invalid or expired.
    KeyRejected,
    /// Quota exhausted on the service side.
    Quota,
    /// Session configuration rejected (language, voice, parameters).
    Configuration,
    /// Connection lost or service unreachable or failing.
    Network,
    /// Unexpected message or protocol violation.
    Protocol,
    /// Closed on purpose by Anyvox.
    Local,
}

impl CloseReason {
    /// Error code to surface, or `None` for an expected closure.
    pub const fn error_code(self) -> Option<ErrorCode> {
        match self {
            Self::Inactivity | Self::Deadline | Self::Local => None,
            Self::KeyMissing => Some(ErrorCode::ApiKeyMissing),
            Self::KeyRejected => Some(ErrorCode::ApiKeyRejected),
            Self::Quota => Some(ErrorCode::QuotaExceeded),
            Self::Configuration => Some(ErrorCode::ConfigurationRejected),
            Self::Network => Some(ErrorCode::Network),
            Self::Protocol => Some(ErrorCode::Protocol),
        }
    }

    /// Cause to block on, or `None` if the closure allows a later retry.
    pub const fn block_cause(self) -> Option<BlockCause> {
        match self {
            Self::KeyMissing => Some(BlockCause::KeyMissing),
            Self::KeyRejected => Some(BlockCause::KeyRejected),
            Self::Quota => Some(BlockCause::Quota),
            Self::Configuration => Some(BlockCause::Configuration),
            Self::Inactivity | Self::Deadline | Self::Network | Self::Protocol | Self::Local => {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [CloseReason; 9] = [
        CloseReason::Inactivity,
        CloseReason::Deadline,
        CloseReason::KeyMissing,
        CloseReason::KeyRejected,
        CloseReason::Quota,
        CloseReason::Configuration,
        CloseReason::Network,
        CloseReason::Protocol,
        CloseReason::Local,
    ];

    #[test]
    fn blocking_reasons_report_an_error() {
        for reason in ALL {
            if let Some(cause) = reason.block_cause() {
                assert_eq!(reason.error_code(), Some(cause.error_code()), "{reason:?}");
            }
        }
    }

    #[test]
    fn expected_closures_are_silent() {
        assert_eq!(CloseReason::Local.error_code(), None);
        assert_eq!(CloseReason::Inactivity.error_code(), None);
        assert_eq!(CloseReason::Deadline.error_code(), None);
    }
}
