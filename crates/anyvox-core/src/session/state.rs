//! States of the per-direction session state machine.

use crate::error::ErrorCode;

/// Why a direction is blocked. Blocked directions never retry on their own
/// and always fall back to pass-through: the user is never muted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockCause {
    /// No API key is stored.
    KeyMissing,
    /// The service rejected the API key.
    KeyRejected,
    /// The service wants the key's project verified first.
    VerificationRequired,
    /// The service stopped the key's project over its billing.
    BillingStopped,
    /// Service quota exhausted.
    Quota,
    /// Local monthly spending cap reached.
    Budget,
    /// Session configuration rejected by the service.
    Configuration,
}

impl BlockCause {
    /// Error code reported to the interface for this cause.
    pub const fn error_code(self) -> ErrorCode {
        match self {
            Self::KeyMissing => ErrorCode::ApiKeyMissing,
            Self::KeyRejected => ErrorCode::ApiKeyRejected,
            Self::VerificationRequired => ErrorCode::KeyVerificationRequired,
            Self::BillingStopped => ErrorCode::BillingStopped,
            Self::Quota => ErrorCode::QuotaExceeded,
            Self::Budget => ErrorCode::BudgetReached,
            Self::Configuration => ErrorCode::ConfigurationRejected,
        }
    }
}

/// State of one direction's translation session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SessionState {
    /// Translation off; session closed; outbound passes the original voice through.
    #[default]
    Off,
    /// Session closed, waiting for speech.
    Dormant,
    /// Session opening; pre-roll audio is held back.
    Connecting,
    /// Session open and audio being sent.
    Streaming,
    /// Session open, local silence: nothing is sent.
    Idle,
    /// Session A still open while replacement session B opens.
    Renewing,
    /// Session kept open after the user switched translation off; pass-through.
    Warm,
    /// Session closed after a network error, waiting before the next attempt.
    Backoff,
    /// Session closed for a cause that needs the user; pass-through.
    Blocked(BlockCause),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_off() {
        assert_eq!(SessionState::default(), SessionState::Off);
    }

    #[test]
    fn every_block_cause_has_an_error_code() {
        assert_eq!(BlockCause::Budget.error_code(), ErrorCode::BudgetReached);
        assert_eq!(
            BlockCause::KeyMissing.error_code(),
            ErrorCode::ApiKeyMissing
        );
        assert_eq!(
            BlockCause::KeyRejected.error_code(),
            ErrorCode::ApiKeyRejected
        );
    }
}
