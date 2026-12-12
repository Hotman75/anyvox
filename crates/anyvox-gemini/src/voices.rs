//! [`VoiceCatalog`] over `GET /v1beta/voices?type=prebuilt`, paginated.

use std::fmt;
use std::sync::Arc;

use anyvox_core::config::voices::VoiceName;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::voice_catalog::VoiceCatalog;
use anyvox_core::session::close_reason::CloseReason;
use ureq::Agent;
use ureq::http::HeaderValue;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::config::ClientConfig;
use crate::endpoint::Endpoint;
use crate::protocol::close::classify_http;
use crate::protocol::voice_list::parse_page;
use crate::tls;
use crate::transport::{KEY_HEADER, key_header};

/// Largest page the documentation allows.
const PAGE_SIZE: &str = "1000";
/// Pages read at most, in case the service keeps returning tokens.
const MAX_PAGES: usize = 50;
/// Largest body read per page.
const MAX_BODY: u64 = 4 * 1024 * 1024;

/// Lists prebuilt voices with the stored key. Blocking: never call it from
/// an audio thread.
///
/// Redirections are never followed (the key header would go with them):
/// any `3xx` answer is an error.
pub struct GeminiVoiceCatalog {
    secrets: Arc<dyn SecretStore>,
    endpoint: Endpoint,
    agent: Agent,
}

impl GeminiVoiceCatalog {
    /// Catalog of the real service with default settings.
    pub fn new(secrets: Arc<dyn SecretStore>) -> Self {
        Self::with_settings(secrets, Endpoint::google(), &ClientConfig::default())
    }

    /// Catalog at `endpoint` with `config`.
    pub fn with_settings(
        secrets: Arc<dyn SecretStore>,
        endpoint: Endpoint,
        config: &ClientConfig,
    ) -> Self {
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .root_certs(RootCerts::WebPki)
            .unversioned_rustls_crypto_provider(tls::crypto_provider())
            .build();
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(config.http_timeout))
            .tls_config(tls)
            .build()
            .new_agent();
        Self {
            secrets,
            endpoint,
            agent,
        }
    }

    fn page(&self, key: &HeaderValue, token: Option<&str>) -> Result<(u16, String), ErrorCode> {
        let mut request = self
            .agent
            .get(self.endpoint.voices_url())
            .query("type", "prebuilt")
            .query("page_size", PAGE_SIZE)
            // Clones the handle to the header's buffer, not the key text.
            .header(KEY_HEADER, key.clone());
        if let Some(token) = token {
            request = request.query("page_token", token);
        }
        let mut response = request.call().map_err(|error| {
            log::warn!("gemini: voice list request failed ({})", error_kind(&error));
            ErrorCode::Network
        })?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BODY)
            .read_to_string()
            .map_err(|_| ErrorCode::Network)?;
        Ok((status, body))
    }
}

impl GeminiVoiceCatalog {
    /// Reads at most `pages` pages; the flag tells whether the list ended.
    fn read(&self, pages: usize) -> Result<(Vec<VoiceName>, bool), ErrorCode> {
        let key = self
            .secrets
            .load_api_key()?
            .ok_or(ErrorCode::ApiKeyMissing)?;
        // A key that cannot be a header value cannot be valid either.
        let key = key_header(&key).map_err(error_code)?;
        let mut voices = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..pages {
            let (status, body) = self.page(&key, token.as_deref())?;
            if (300..400).contains(&status) {
                log::warn!("gemini: voice list redirected with status {status}, not followed");
                return Err(ErrorCode::Protocol);
            }
            if status != 200 {
                let reason = classify_http(status, &body);
                log::warn!("gemini: voice list refused with status {status} ({reason:?})");
                return Err(error_code(reason));
            }
            let page = parse_page(&body).map_err(|_| ErrorCode::Protocol)?;
            voices.extend(page.ids.into_iter().filter_map(VoiceName::new));
            match page.next_page_token {
                Some(next) => token = Some(next),
                None => return Ok((voices, true)),
            }
        }
        Ok((voices, false))
    }
}

impl VoiceCatalog for GeminiVoiceCatalog {
    fn list_prebuilt(&self) -> Result<Vec<VoiceName>, ErrorCode> {
        match self.read(MAX_PAGES)? {
            (voices, true) => Ok(voices),
            (_, false) => {
                log::warn!("gemini: voice list has too many pages");
                Err(ErrorCode::Protocol)
            }
        }
    }

    /// One page is enough to know whether the service takes the key.
    fn check_key(&self) -> Result<(), ErrorCode> {
        self.read(1).map(|_| ())
    }
}

impl fmt::Debug for GeminiVoiceCatalog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeminiVoiceCatalog")
            .field("endpoint", &self.endpoint)
            .finish_non_exhaustive()
    }
}

/// Error code for a refused voice-list request.
fn error_code(reason: CloseReason) -> ErrorCode {
    reason.error_code().unwrap_or(ErrorCode::Protocol)
}

/// Kind of a transport failure, without any detail that could hold a URL
/// or a header.
fn error_kind(error: &ureq::Error) -> &'static str {
    match error {
        ureq::Error::Timeout(_) => "timeout",
        ureq::Error::HostNotFound => "host not found",
        ureq::Error::ConnectionFailed => "connection failed",
        ureq::Error::Io(_) => "i/o",
        ureq::Error::Tls(_) => "tls",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_no_header_can_carry_is_rejected() {
        // The path `list_prebuilt` takes when `key_header` refuses a key.
        assert_eq!(
            error_code(CloseReason::KeyRejected),
            ErrorCode::ApiKeyRejected
        );
    }
}
