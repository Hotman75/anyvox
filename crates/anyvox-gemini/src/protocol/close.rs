//! Classification of closures and handshake refusals into [`CloseReason`].
//!
//! Observed on the real service:
//! - `1007` "API key not valid. Please pass a valid API key." (bad key,
//!   about 90 ms after opening, before `setupComplete`);
//! - `1007` "Setup message must only be sent once, as the first message.";
//! - `1008` "Connection aborted because the client failed to close the
//!   connection after receiving a GoAway signal once the session durat"
//!   (reason truncated by the service);
//! - `1000` with an empty reason.
//!
//! Documented, not observed: `1006` for a network cut; `1008` for
//! inactivity ("Session closed due to client inactivity."), for an invalid
//! or expired key and for an unsupported model or region; `1011` for
//! `429 RESOURCE_EXHAUSTED` and for `500`, `503`, `504`.
//!
//! Hypotheses, to confirm against the real service: `1007` without a key
//! message is a refused configuration; `1011` is a quota closure only when
//! its reason mentions `RESOURCE_EXHAUSTED` or quota, otherwise a server
//! failure (retried as network); a `1000` the client did not ask for is
//! treated as a network loss so the session is reopened. Matching on reason
//! text is case-insensitive.

use anyvox_core::session::close_reason::CloseReason;

/// Close frame received from the server.
pub(crate) fn classify_close(code: u16, reason: &str) -> CloseReason {
    let reason = reason.to_ascii_lowercase();
    let mentions = |needle: &str| reason.contains(needle);
    match code {
        1007 if mentions("api key") => CloseReason::KeyRejected,
        1007 if mentions("setup message must only be sent once") => CloseReason::Protocol,
        1007 => CloseReason::Configuration,
        1008 if mentions("inactivity") => CloseReason::Inactivity,
        1008 if mentions("goaway") => CloseReason::Deadline,
        1008 if mentions("api key") => CloseReason::KeyRejected,
        1008 => CloseReason::Protocol,
        1011 if mentions("resource_exhausted") || mentions("quota") => CloseReason::Quota,
        1000 | 1001 | 1006 | 1011 | 1012 | 1013 | 1014 => CloseReason::Network,
        _ => CloseReason::Protocol,
    }
}

/// HTTP answer instead of a WebSocket upgrade (or to the voice list).
pub(crate) fn classify_http(status: u16, body: &str) -> CloseReason {
    match status {
        401 | 403 => CloseReason::KeyRejected,
        400 if body.to_ascii_lowercase().contains("api key") => CloseReason::KeyRejected,
        400 => CloseReason::Configuration,
        429 => CloseReason::Quota,
        500..=599 => CloseReason::Network,
        _ => CloseReason::Protocol,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_closures() {
        assert_eq!(
            classify_close(1007, "API key not valid. Please pass a valid API key."),
            CloseReason::KeyRejected
        );
        assert_eq!(
            classify_close(
                1007,
                "Setup message must only be sent once, as the first message."
            ),
            CloseReason::Protocol
        );
        assert_eq!(
            classify_close(
                1008,
                "Connection aborted because the client failed to close the connection after receiving a GoAway signal once the session durat"
            ),
            CloseReason::Deadline
        );
        assert_eq!(classify_close(1000, ""), CloseReason::Network);
    }

    #[test]
    fn documented_closures() {
        assert_eq!(
            classify_close(1008, "Session closed due to client inactivity."),
            CloseReason::Inactivity
        );
        assert_eq!(
            classify_close(1008, "API key expired."),
            CloseReason::KeyRejected
        );
        assert_eq!(
            classify_close(1008, "Model not supported"),
            CloseReason::Protocol
        );
        assert_eq!(
            classify_close(1011, "RESOURCE_EXHAUSTED: quota"),
            CloseReason::Quota
        );
        assert_eq!(classify_close(1011, "Internal error"), CloseReason::Network);
        assert_eq!(classify_close(1006, ""), CloseReason::Network);
        assert_eq!(
            classify_close(1007, "Invalid language"),
            CloseReason::Configuration
        );
        assert_eq!(classify_close(4000, ""), CloseReason::Protocol);
    }

    #[test]
    fn http_refusals() {
        assert_eq!(classify_http(403, ""), CloseReason::KeyRejected);
        assert_eq!(
            classify_http(400, r#"{"error":{"message":"API key not valid."}}"#),
            CloseReason::KeyRejected
        );
        assert_eq!(classify_http(400, "bad"), CloseReason::Configuration);
        assert_eq!(classify_http(429, ""), CloseReason::Quota);
        assert_eq!(classify_http(503, ""), CloseReason::Network);
        assert_eq!(classify_http(404, ""), CloseReason::Protocol);
    }
}
