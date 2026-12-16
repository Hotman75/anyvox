//! Classification of closures and handshake refusals into [`CloseReason`].
//!
//! Observed on the real service:
//! - `1007` "API key not valid. Please pass a valid API key." (bad key,
//!   about 90 ms after opening, before `setupComplete`);
//! - `1007` "Setup message must only be sent once, as the first message.";
//! - `1008` "Connection aborted because the client failed to close the
//!   connection after receiving a GoAway signal once the session durat"
//!   (reason truncated by the service);
//! - `1008` "models/… is not found for API version v1beta, or is not
//!   supported for bidiGenerateContent. Call " (unknown model, or one that
//!   does not translate live; before `setupComplete`);
//! - `1007` "* BidiGenerateContentRequest.setup.model: unexpected model name
//!   format" (malformed model name);
//! - `1000` with an empty reason.
//!
//! Documented, not observed: `1006` for a network cut; `1008` for
//! inactivity ("Session closed due to client inactivity."), for an invalid
//! or expired key and for an unsupported region; `1011` for
//! `429 RESOURCE_EXHAUSTED` and for `500`, `503`, `504`; HTTP `403` carrying
//! `FREE_TIER_VERIFICATION_REQUIRED`, or a message saying that the project
//! "must be verified", for a project to verify first (the key itself is
//! good); HTTP `402` for depleted prepaid credit. Other `403` answers cover a
//! refused key as well as a project denied access or with a payment issue:
//! nothing tells them apart for sure, so all read as a refused key.
//!
//! Hypotheses, to confirm against the real service: `1007` without a key
//! message is a refused configuration; `1011` is a quota closure only when
//! its reason mentions `RESOURCE_EXHAUSTED` or quota, otherwise a server
//! failure (retried as network); a `1000` the client did not ask for is
//! treated as a network loss so the session is reopened; a `1008` with
//! the verification wording means the same as the `403`. Matching on reason
//! text is case-insensitive.
//!
//! The documentation lists four causes for `1008`: inactivity, ignored
//! `goAway`, invalid key, unsupported model or region. All but the region
//! have a recognisable reason; a refused model is told apart by its name
//! (`model` in the reason). Any other `1008` before `setupComplete` is taken
//! as an unsupported region (hypothesis: no reason text is documented for
//! it, and a refused region cannot have let the session start); after
//! `setupComplete` it is a protocol error. `1011` other than quota and `5xx`
//! answers are server failures (`500`, `503`, `504` documented), classified
//! as an unavailable service.

use anyvox_core::session::close_reason::CloseReason;

/// Documented wording of a refusal until the key's project is verified: the
/// error's reason, and its message.
const VERIFICATION_WORDING: [&str; 2] = ["free_tier_verification_required", "must be verified"];

/// Whether `text`, in lower case, asks to verify the key's project.
fn asks_verification(text: &str) -> bool {
    VERIFICATION_WORDING
        .iter()
        .any(|wording| text.contains(wording))
}

/// Close frame received from the server; `ready` tells whether the session
/// had received `setupComplete`.
pub(crate) fn classify_close(code: u16, reason: &str, ready: bool) -> CloseReason {
    let reason = reason.to_ascii_lowercase();
    let mentions = |needle: &str| reason.contains(needle);
    match code {
        1007 if mentions("api key") => CloseReason::KeyRejected,
        1007 if mentions("setup message must only be sent once") => CloseReason::Protocol,
        1007 if mentions("setup.model") => CloseReason::ModelUnavailable,
        1007 => CloseReason::Configuration,
        1008 if asks_verification(&reason) => CloseReason::VerificationRequired,
        1008 if mentions("inactivity") => CloseReason::Inactivity,
        1008 if mentions("goaway") => CloseReason::Deadline,
        1008 if mentions("api key") => CloseReason::KeyRejected,
        1008 if !ready
            && mentions("model")
            && !["location", "region", "country"].into_iter().any(mentions) =>
        {
            CloseReason::ModelUnavailable
        }
        1008 if !ready => CloseReason::RegionUnsupported,
        1008 => CloseReason::Protocol,
        1011 if mentions("resource_exhausted") || mentions("quota") => CloseReason::Quota,
        1011 | 1013 => CloseReason::ServiceUnavailable,
        1000 | 1001 | 1006 | 1012 | 1014 => CloseReason::Network,
        _ => CloseReason::Protocol,
    }
}

/// HTTP answer instead of a WebSocket upgrade (or to the voice list).
///
/// The body of a refused upgrade may be cut or missing (the WebSocket client
/// keeps only what came with the headers): a project to verify then reads as
/// a refused key.
pub(crate) fn classify_http(status: u16, body: &str) -> CloseReason {
    let body = body.to_ascii_lowercase();
    match status {
        402 => CloseReason::BillingStopped,
        403 if asks_verification(&body) => CloseReason::VerificationRequired,
        401 | 403 => CloseReason::KeyRejected,
        400 if body.contains("api key") => CloseReason::KeyRejected,
        400 => CloseReason::Configuration,
        429 => CloseReason::Quota,
        500..=599 => CloseReason::ServiceUnavailable,
        _ => CloseReason::Protocol,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_closures() {
        assert_eq!(
            classify_close(
                1007,
                "API key not valid. Please pass a valid API key.",
                false
            ),
            CloseReason::KeyRejected
        );
        assert_eq!(
            classify_close(
                1007,
                "Setup message must only be sent once, as the first message.",
                true
            ),
            CloseReason::Protocol
        );
        assert_eq!(
            classify_close(
                1008,
                "Connection aborted because the client failed to close the connection after receiving a GoAway signal once the session durat",
                true
            ),
            CloseReason::Deadline
        );
        assert_eq!(classify_close(1000, "", true), CloseReason::Network);
        assert_eq!(
            classify_close(
                1008,
                "models/gemini-x is not found for API version v1beta, or is not supported for bidiGenerateContent. Call ModelService",
                false
            ),
            CloseReason::ModelUnavailable
        );
        assert_eq!(
            classify_close(
                1007,
                "* BidiGenerateContentRequest.setup.model: unexpected model name format",
                false
            ),
            CloseReason::ModelUnavailable
        );
    }

    #[test]
    fn documented_closures() {
        assert_eq!(
            classify_close(1008, "Session closed due to client inactivity.", true),
            CloseReason::Inactivity
        );
        assert_eq!(
            classify_close(1008, "API key expired.", true),
            CloseReason::KeyRejected
        );
        assert_eq!(
            classify_close(1008, "Model not supported", false),
            CloseReason::ModelUnavailable
        );
        for reason in [
            "Region not supported",
            "User location is not supported for this model",
            "This model is not available in your region",
            "This model is not available in your country",
            "",
        ] {
            assert_eq!(
                classify_close(1008, reason, false),
                CloseReason::RegionUnsupported,
                "{reason}"
            );
        }
        assert_eq!(
            classify_close(1008, "Model not supported", true),
            CloseReason::Protocol
        );
        assert_eq!(
            classify_close(1011, "RESOURCE_EXHAUSTED: quota", true),
            CloseReason::Quota
        );
        assert_eq!(
            classify_close(1011, "Internal error", true),
            CloseReason::ServiceUnavailable
        );
        assert_eq!(classify_close(1006, "", true), CloseReason::Network);
        assert_eq!(
            classify_close(1007, "Invalid language", true),
            CloseReason::Configuration
        );
        assert_eq!(classify_close(4000, "", true), CloseReason::Protocol);
    }

    #[test]
    fn a_project_to_verify_is_not_a_refused_key() {
        // The shape of the body around the documented wording is made up.
        for body in [
            r#"{"error":{"message":"free_tier_verification_required"}}"#,
            "API key: FREE_TIER_VERIFICATION_REQUIRED",
            "Project 123456789012 must be verified before it can use the Gemini API Free tier.",
        ] {
            assert_eq!(
                classify_http(403, body),
                CloseReason::VerificationRequired,
                "{body}"
            );
            for ready in [false, true] {
                assert_eq!(
                    classify_close(1008, body, ready),
                    CloseReason::VerificationRequired,
                    "{body}"
                );
            }
        }
        assert_eq!(
            classify_http(403, r#"{"error":{"message":"Permission denied."}}"#),
            CloseReason::KeyRejected
        );
    }

    #[test]
    fn http_refusals() {
        assert_eq!(classify_http(402, ""), CloseReason::BillingStopped);
        assert_eq!(classify_http(403, ""), CloseReason::KeyRejected);
        assert_eq!(
            classify_http(400, r#"{"error":{"message":"API key not valid."}}"#),
            CloseReason::KeyRejected
        );
        assert_eq!(classify_http(400, "bad"), CloseReason::Configuration);
        assert_eq!(classify_http(429, ""), CloseReason::Quota);
        assert_eq!(classify_http(503, ""), CloseReason::ServiceUnavailable);
        assert_eq!(classify_http(404, ""), CloseReason::Protocol);
    }
}
