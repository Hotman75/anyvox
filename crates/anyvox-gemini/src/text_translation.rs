//! [`TextTranslation`] over `generateContent` with a text model.

use std::fmt;
use std::sync::Arc;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::text_translation::{
    TextRefusal, TextTranslation, TranslatedText, TypedText,
};
use anyvox_core::session::close_reason::CloseReason;
use ureq::Agent;

use crate::config::ClientConfig;
use crate::endpoint::Endpoint;
use crate::http::{self, error_kind};
use crate::protocol::close::classify_http;
use crate::protocol::text_generation::{Answer, read_answer, retry_after, translation_request};
use crate::transport::{KEY_HEADER, key_header};

/// Largest answer read.
const MAX_BODY: u64 = 256 * 1024;

/// Translates typed texts with the stored key. Blocking: never call it from
/// an audio thread.
///
/// Redirections are never followed (the key header would go with them).
/// Only statuses and error kinds are logged, never the key, a text or an
/// answer.
pub struct GeminiTextTranslation {
    secrets: Arc<dyn SecretStore>,
    endpoint: Endpoint,
    model: String,
    agent: Agent,
}

impl GeminiTextTranslation {
    /// Translation by the real service with default settings.
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        Self::with_settings(secrets, Endpoint::google(), &ClientConfig::default())
    }

    /// Translation at `endpoint` with `config`.
    pub fn with_settings(
        secrets: Arc<dyn SecretStore>,
        endpoint: Endpoint,
        config: &ClientConfig,
    ) -> Self {
        Self {
            secrets,
            endpoint,
            model: config.text_model.clone(),
            agent: http::agent(config.text_timeout),
        }
    }
}

impl TextTranslation for GeminiTextTranslation {
    fn translate(&self, typed: &TypedText) -> Result<TranslatedText, TextRefusal> {
        let Some(models) = self.endpoint.models_url() else {
            log::warn!("gemini: no text address configured");
            return Err(ErrorCode::Internal.into());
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
            .post(format!("{models}/{}:generateContent", self.model))
            .header(KEY_HEADER, header?)
            .header("content-type", "application/json")
            .send(translation_request(typed))
            // Timed out, the service may still have counted a few tokens
            // that the usage accounts will not see.
            .map_err(|error| {
                log::warn!("gemini: text request failed ({})", error_kind(&error));
                ErrorCode::Network
            })?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_string()
            .map_err(|error| {
                log::warn!("gemini: text answer unreadable ({})", error_kind(&error));
                ErrorCode::Network
            })?;
        if status != 200 {
            let code = match classify_http(status, &body) {
                // Said of a voice session elsewhere: here, nothing the user
                // can set explains it.
                CloseReason::Configuration => ErrorCode::TextUnavailable,
                reason => reason.error_code().unwrap_or(ErrorCode::Protocol),
            };
            log::warn!("gemini: text refused with status {status} ({code:?})");
            return Err(TextRefusal {
                retry_after: retry_after(&body),
                ..code.into()
            });
        }
        let (answer, tokens) = read_answer(&body);
        let code = match answer {
            Answer::Text(text) => return Ok(TranslatedText { text, tokens }),
            Answer::Declined => ErrorCode::TextRefused,
            Answer::Unusable => ErrorCode::Protocol,
        };
        log::warn!("gemini: text answer without a translation ({code:?})");
        Err(TextRefusal {
            tokens,
            ..code.into()
        })
    }
}

impl fmt::Debug for GeminiTextTranslation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeminiTextTranslation")
            .field("endpoint", &self.endpoint)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}
