//! [`VoicePreview`] over `POST /v1beta/interactions` with the speech model.

use std::fmt;
use std::sync::Arc;

use anyvox_core::config::voices::VoiceName;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::voice_preview::VoicePreview;
use ureq::Agent;

use crate::config::ClientConfig;
use crate::endpoint::Endpoint;
use crate::http::{self, error_kind};
use crate::protocol::close::classify_http;
use crate::protocol::interaction::{speech_request, speech_samples};
use crate::transport::{KEY_HEADER, key_header};

/// Largest answer read: about a minute of base64 audio, far beyond a short
/// sentence.
const MAX_BODY: u64 = 4 * 1024 * 1024;

/// Speaks a sentence with the stored key. Blocking: never call it from an
/// audio thread.
///
/// Redirections are never followed (the key header would go with them).
/// Only statuses and error kinds are logged, never the key, the sentence
/// or an answer.
///
/// HYPOTHESIS: the documentation shows this model with a few named voices
/// only. That it also takes the ids of the extended voice library is not
/// confirmed; a refusal is reported as [`ErrorCode::VoiceUnknown`].
pub struct GeminiVoicePreview {
    secrets: Arc<dyn SecretStore>,
    endpoint: Endpoint,
    model: String,
    agent: Agent,
}

impl GeminiVoicePreview {
    /// Speech of the real service with default settings.
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        Self::with_settings(secrets, Endpoint::google(), &ClientConfig::default())
    }

    /// Speech at `endpoint` with `config`.
    pub fn with_settings(
        secrets: Arc<dyn SecretStore>,
        endpoint: Endpoint,
        config: &ClientConfig,
    ) -> Self {
        Self {
            secrets,
            endpoint,
            model: config.preview_model.clone(),
            agent: http::agent(config.preview_timeout),
        }
    }
}

impl VoicePreview for GeminiVoicePreview {
    fn speak(&self, voice: &VoiceName, text: &str) -> Result<Vec<i16>, ErrorCode> {
        let Some(url) = self.endpoint.interactions_url() else {
            log::warn!("gemini: no speech address configured");
            return Err(ErrorCode::Internal);
        };
        let key = self
            .secrets
            .load_api_key()?
            .ok_or(ErrorCode::ApiKeyMissing)?;
        let header =
            key_header(&key).map_err(|reason| reason.error_code().unwrap_or(ErrorCode::Protocol));
        drop(key);
        let mut response = self
            .agent
            .post(url)
            .header(KEY_HEADER, header?)
            .header("content-type", "application/json")
            .send(speech_request(&self.model, voice.as_str(), text))
            .map_err(|error| {
                log::warn!("gemini: speech request failed ({})", error_kind(&error));
                ErrorCode::Network
            })?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_string()
            .map_err(|error| {
                log::warn!("gemini: speech answer unreadable ({})", error_kind(&error));
                ErrorCode::Network
            })?;
        if status != 200 {
            let code = refusal(status, &body);
            log::warn!("gemini: speech refused with status {status} ({code:?})");
            return Err(code);
        }
        speech_samples(&body).map_err(|_| {
            log::warn!("gemini: speech answer without usable audio");
            ErrorCode::Protocol
        })
    }
}

impl fmt::Debug for GeminiVoicePreview {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeminiVoicePreview")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

/// Error code of a refused request. The request is fixed but for the
/// voice: a refusal of its content is a refusal of the voice. A 404 that
/// names the model is about the model.
fn refusal(status: u16, body: &str) -> ErrorCode {
    let code = classify_http(status, body)
        .error_code()
        .unwrap_or(ErrorCode::Protocol);
    match status {
        400 if code != ErrorCode::ApiKeyRejected => ErrorCode::VoiceUnknown,
        404 if body.to_ascii_lowercase().contains("model") => ErrorCode::ConfigurationRejected,
        404 => ErrorCode::VoiceUnknown,
        _ => code,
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
}
