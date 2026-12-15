//! Why a speech request was refused.
//!
//! HYPOTHESES, to confirm against the real service (no refusal of this
//! request has been observed): a country not served or a project without
//! billing answers `400 FAILED_PRECONDITION`, and the causes are told apart
//! by the words of the message, matched without case.

use anyvox_core::error::ErrorCode;
use serde_json::Value;

use super::close::classify_http;

/// Words of a refusal about the place or the billing of the project.
const PROJECT_CAUSES: [&str; 5] = [
    "failed_precondition",
    "location",
    "region",
    "country",
    "billing",
];

/// Error code of a refused speech request. The request is fixed but for the
/// voice: a refusal of its content is a refusal of the voice, unless it
/// speaks of the region, of billing or of the model.
pub(crate) fn refusal(status: u16, body: &str) -> ErrorCode {
    let code = classify_http(status, body)
        .error_code()
        .unwrap_or(ErrorCode::Protocol);
    if !matches!(status, 400 | 404) || code == ErrorCode::ApiKeyRejected {
        return code;
    }
    let reason = reason(body);
    let mentions = |needle: &str| reason.contains(needle);
    // A 400 about the voice may name the model that does not have it.
    let about_model = mentions("model") && (status == 404 || !mentions("voice"));
    if about_model || PROJECT_CAUSES.into_iter().any(mentions) {
        ErrorCode::ConfigurationRejected
    } else {
        ErrorCode::VoiceUnknown
    }
}

/// Status and message of the error in lower case, without its details
/// (links and type names there would mislead); the whole body when it has
/// another shape.
fn reason(body: &str) -> String {
    let value: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let text = |pointer: &str| value.pointer(pointer).and_then(Value::as_str);
    match (text("/error/status"), text("/error/message")) {
        (None, None) => body.to_ascii_lowercase(),
        (status, message) => [status, message]
            .map(Option::unwrap_or_default)
            .join(" ")
            .to_ascii_lowercase(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_are_told_apart() {
        assert_eq!(refusal(400, "bad voice"), ErrorCode::VoiceUnknown);
        assert_eq!(
            refusal(400, "API key not valid."),
            ErrorCode::ApiKeyRejected
        );
        assert_eq!(refusal(403, ""), ErrorCode::ApiKeyRejected);
        assert_eq!(refusal(404, "no such voice"), ErrorCode::VoiceUnknown);
        assert_eq!(
            refusal(404, "Model x is not found"),
            ErrorCode::ConfigurationRejected
        );
        assert_eq!(refusal(503, ""), ErrorCode::Network);
        assert_eq!(refusal(302, ""), ErrorCode::Protocol);
    }

    #[test]
    fn the_region_billing_or_the_model_do_not_accuse_the_voice() {
        for body in [
            "User location is not supported for the API use.",
            "Not available in your country.",
            "Please enable billing on your project.",
            "Model x does not support audio output.",
            r#"{"error":{"message":"No.","status":"FAILED_PRECONDITION"}}"#,
        ] {
            assert_eq!(
                refusal(400, body),
                ErrorCode::ConfigurationRejected,
                "{body}"
            );
        }
    }

    #[test]
    fn a_voice_the_model_does_not_have_is_unknown() {
        for body in [
            "Voice x is not supported by this model.",
            r#"{"error":{"message":"Bad request.","status":"INVALID_ARGUMENT",
                "details":[{"url":"https://example.com/models/region"}]}}"#,
        ] {
            assert_eq!(refusal(400, body), ErrorCode::VoiceUnknown, "{body}");
        }
    }
}
