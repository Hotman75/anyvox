//! Failures the fake can inject: refused handshake, refused setup, closures
//! and abrupt drops, and the close reasons it sends.
//!
//! Reasons marked "observed" were recorded against the real service; the
//! others are placeholders, since the real text has not been seen yet.

use std::time::Duration;

/// Observed: reason of the `1007` closure for an invalid API key.
pub const REASON_INVALID_KEY: &str = "API key not valid. Please pass a valid API key.";

/// Observed: reason of the `1007` closure for a second `setup` message.
pub const REASON_SECOND_SETUP: &str = "Setup message must only be sent once, as the first message.";

/// Observed (truncated by the service to the 123-byte WebSocket limit):
/// reason of the `1008` closure after an ignored `goAway`.
pub const REASON_GOAWAY_IGNORED: &str = "Connection aborted because the client failed to close the connection after receiving a GoAway signal once the session durat";

/// Documented, not observed: reason of the `1008` closure for inactivity.
pub const REASON_INACTIVITY: &str = "Session closed due to client inactivity.";

/// Placeholder (not observed): `1011` closure for an exhausted quota. The
/// documentation maps `429 RESOURCE_EXHAUSTED` to `1011`; the exact text is
/// unknown.
pub const REASON_QUOTA: &str = "RESOURCE_EXHAUSTED: quota exceeded (fake).";

/// Placeholder (not observed): `1007` closure for a refused configuration,
/// such as an unsupported language.
pub const REASON_CONFIG_REFUSED: &str = "Invalid argument: unsupported configuration (fake).";

/// Observed reason for a model the service does not know (cut by the
/// service), with a made-up name.
pub const REASON_UNKNOWN_MODEL: &str = "models/retired is not found for API version v1beta, or is not supported for bidiGenerateContent. Call ModelService";

/// Placeholder: `1007` closure for a message the fake cannot parse.
pub const REASON_INVALID_MESSAGE: &str = "Invalid JSON payload (fake).";

/// What the fake does with the HTTP upgrade request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HandshakeBehavior {
    /// Upgrades to WebSocket.
    Accept,
    /// Answers with this HTTP status instead of upgrading.
    Reject {
        /// HTTP status code.
        status: u16,
    },
}

/// A way to end a connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Sends a close frame with this code and reason.
    Close {
        /// WebSocket close code.
        code: u16,
        /// Close reason text.
        reason: String,
    },
    /// Drops the TCP connection without a close frame.
    Drop,
    /// Keeps the TCP connection open but neither sends nor reads anything
    /// more: a half-dead peer, as after a silent network cut.
    Stall,
}

impl Fault {
    /// A close frame with `code` and `reason`.
    pub fn close(code: u16, reason: &str) -> Self {
        Self::Close {
            code,
            reason: reason.to_owned(),
        }
    }
}

/// What the fake does once it has read the client's `setup` message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupBehavior {
    /// Answers `setupComplete` after `latency` (scenario time).
    Complete {
        /// Delay before `setupComplete`.
        latency: Duration,
    },
    /// Ends the connection instead of answering.
    Fail(Fault),
    /// Never answers, but keeps reading what the client sends.
    Ignore,
}

/// A fault injected `after` the `setupComplete` message (scenario time).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedFault {
    /// Delay after `setupComplete`.
    pub after: Duration,
    /// What happens then.
    pub fault: Fault,
}
