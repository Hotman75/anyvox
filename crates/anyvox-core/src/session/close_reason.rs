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
    /// The service wants the key's project verified first (the key itself is
    /// good).
    VerificationRequired,
    /// The service stopped the key's project over its billing (prepaid
    /// credit used up, for instance).
    BillingStopped,
    /// Quota exhausted on the service side.
    Quota,
    /// Session configuration rejected (language, voice, parameters).
    Configuration,
    /// Connection lost or service unreachable or failing, cause unknown.
    Network,
    /// No route to the service: no Internet access, name not resolved or
    /// connection timed out.
    Offline,
    /// The service was reached but refused or failed to serve (server
    /// error, connection refused, setup never acknowledged).
    ServiceUnavailable,
    /// Region not supported by the service.
    RegionUnsupported,
    /// The service does not know the translation model any more (renamed or
    /// retired).
    ModelUnavailable,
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
            Self::VerificationRequired => Some(ErrorCode::KeyVerificationRequired),
            Self::BillingStopped => Some(ErrorCode::BillingStopped),
            Self::Quota => Some(ErrorCode::QuotaExceeded),
            Self::Configuration | Self::RegionUnsupported | Self::ModelUnavailable => {
                Some(ErrorCode::ConfigurationRejected)
            }
            Self::Network | Self::Offline | Self::ServiceUnavailable => Some(ErrorCode::Network),
            Self::Protocol => Some(ErrorCode::Protocol),
        }
    }

    /// Whether the closure is a connection problem, retried after a delay.
    pub const fn is_network(self) -> bool {
        matches!(
            self,
            Self::Network | Self::Offline | Self::ServiceUnavailable | Self::Protocol
        )
    }

    /// Cause to block on, or `None` if the closure allows a later retry.
    pub const fn block_cause(self) -> Option<BlockCause> {
        match self {
            Self::KeyMissing => Some(BlockCause::KeyMissing),
            Self::KeyRejected => Some(BlockCause::KeyRejected),
            Self::VerificationRequired => Some(BlockCause::VerificationRequired),
            Self::BillingStopped => Some(BlockCause::BillingStopped),
            Self::Quota => Some(BlockCause::Quota),
            Self::Configuration | Self::RegionUnsupported | Self::ModelUnavailable => {
                Some(BlockCause::Configuration)
            }
            Self::Inactivity
            | Self::Deadline
            | Self::Network
            | Self::Offline
            | Self::ServiceUnavailable
            | Self::Protocol
            | Self::Local => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [CloseReason; 15] = [
        CloseReason::Inactivity,
        CloseReason::Deadline,
        CloseReason::KeyMissing,
        CloseReason::KeyRejected,
        CloseReason::VerificationRequired,
        CloseReason::BillingStopped,
        CloseReason::Quota,
        CloseReason::Configuration,
        CloseReason::Network,
        CloseReason::Offline,
        CloseReason::ServiceUnavailable,
        CloseReason::RegionUnsupported,
        CloseReason::ModelUnavailable,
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
    fn connection_problems_are_retried_as_network() {
        for reason in [
            CloseReason::Network,
            CloseReason::Offline,
            CloseReason::ServiceUnavailable,
        ] {
            assert!(reason.is_network(), "{reason:?}");
            assert_eq!(reason.block_cause(), None);
            assert_eq!(reason.error_code(), Some(ErrorCode::Network));
        }
        assert_eq!(
            CloseReason::RegionUnsupported.block_cause(),
            Some(BlockCause::Configuration)
        );
    }

    #[test]
    fn expected_closures_are_silent() {
        assert_eq!(CloseReason::Local.error_code(), None);
        assert_eq!(CloseReason::Inactivity.error_code(), None);
        assert_eq!(CloseReason::Deadline.error_code(), None);
    }
}
