//! Download of the latest published language catalog.
//!
//! The service publishes no list of languages (only a page of
//! documentation), so Anyvox publishes its own data file and reads the
//! latest version at start-up. This module only fetches the bytes: no key,
//! no header of the user's, a short timeout and a bounded size. Checking the
//! content is the caller's job (`anyvox-store`).

use std::fmt;
use std::time::Duration;

use anyvox_core::error::ErrorCode;
use ureq::Agent;

use crate::endpoint::{EndpointError, is_allowed};
use crate::http::{self, error_kind};

/// Latest published catalog: the data file of the main branch of the
/// public repository.
pub const PUBLISHED_LANGUAGE_CATALOG_URL: &str =
    "https://raw.githubusercontent.com/Hotman75/anyvox/main/data/languages.json";

/// Longest wait for the whole download.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Largest document read. The current file is under 4 KiB.
pub const MAX_CATALOG_BYTES: u64 = 64 * 1024;

/// Fetches the published language catalog. Blocking: call it from a
/// background thread.
pub struct CatalogDownload {
    url: String,
    agent: Agent,
}

impl CatalogDownload {
    /// Download of [`PUBLISHED_LANGUAGE_CATALOG_URL`].
    pub fn published() -> Self {
        Self {
            url: PUBLISHED_LANGUAGE_CATALOG_URL.to_owned(),
            agent: http::agent(TIMEOUT),
        }
    }

    /// Download from `url`: `https://`, or `http://` to the loopback host
    /// (a local server in tests).
    pub fn new(url: impl Into<String>) -> Result<Self, EndpointError> {
        let url = url.into();
        if !is_allowed(&url, "https", "http") {
            return Err(EndpointError::CatalogUrl);
        }
        Ok(Self {
            url,
            agent: http::agent(TIMEOUT),
        })
    }

    /// The document's bytes. Any answer other than `200` (redirections
    /// included) and any document over [`MAX_CATALOG_BYTES`] are errors.
    pub fn fetch(&self) -> Result<Vec<u8>, ErrorCode> {
        let mut response = self.agent.get(&self.url).call().map_err(|error| {
            log::info!("languages: download failed ({})", error_kind(&error));
            ErrorCode::Network
        })?;
        let status = response.status().as_u16();
        if status != 200 {
            log::info!("languages: download answered with status {status}");
            return Err(if status >= 500 {
                ErrorCode::Network
            } else {
                ErrorCode::Protocol
            });
        }
        response
            .body_mut()
            .with_config()
            .limit(MAX_CATALOG_BYTES)
            .read_to_vec()
            .map_err(|error| match error {
                ureq::Error::BodyExceedsLimit(_) => {
                    log::info!("languages: downloaded document too large");
                    ErrorCode::Protocol
                }
                other => {
                    log::info!("languages: download failed ({})", error_kind(&other));
                    ErrorCode::Network
                }
            })
    }
}

impl fmt::Debug for CatalogDownload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CatalogDownload")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_secure_or_loopback_addresses() {
        assert!(CatalogDownload::new(PUBLISHED_LANGUAGE_CATALOG_URL).is_ok());
        assert!(CatalogDownload::new("http://127.0.0.1:9/languages.json").is_ok());
        for url in [
            "http://example.com/languages.json",
            "ftp://example.com/languages.json",
            "https://user@example.com/languages.json",
            "",
        ] {
            assert_eq!(
                CatalogDownload::new(url).unwrap_err(),
                EndpointError::CatalogUrl,
                "{url}"
            );
        }
    }
}
