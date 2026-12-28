//! Addresses of the service.
//!
//! The key travels in a header, so an address must never send it in clear
//! over the network: only `wss://` and `https://` are accepted, except
//! `ws://` and `http://` to the loopback host (a local fake in tests).

use std::fmt;

use tokio_tungstenite::tungstenite::http::Uri;

/// Live API WebSocket endpoint of the real service.
const GOOGLE_LIVE_URL: &str = "wss://generativelanguage.googleapis.com/ws/google.ai.generativelanguage.v1beta.GenerativeService.BidiGenerateContent";
/// Voice list of the real service.
const GOOGLE_VOICES_URL: &str = "https://generativelanguage.googleapis.com/v1beta/voices";
/// Speech requests of the real service.
const GOOGLE_INTERACTIONS_URL: &str =
    "https://generativelanguage.googleapis.com/v1beta/interactions";

/// Models of the real service, answering typed texts.
const GOOGLE_MODELS_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";

/// Hosts that may be reached without TLS.
const LOOPBACK_HOSTS: [&str; 4] = ["127.0.0.1", "[::1]", "::1", "localhost"];

/// Where the client connects: the real service, or a local fake in tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    live_url: String,
    voices_url: String,
    interactions_url: Option<String>,
    models_url: Option<String>,
}

/// An address [`Endpoint::new`] refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointError {
    /// The Live API address is not a usable `wss://` (or loopback `ws://`)
    /// URL.
    LiveUrl,
    /// The voice-list address is not a usable `https://` (or loopback
    /// `http://`) URL.
    VoicesUrl,
    /// The language catalog address is not a usable `https://` (or
    /// loopback `http://`) URL.
    CatalogUrl,
    /// The speech address is not a usable `https://` (or loopback
    /// `http://`) URL.
    InteractionsUrl,
    /// The address of the models is not a usable `https://` (or loopback
    /// `http://`) URL.
    ModelsUrl,
}

impl fmt::Display for EndpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::LiveUrl => "unsupported Live API address",
            Self::VoicesUrl => "unsupported voice-list address",
            Self::CatalogUrl => "unsupported language catalog address",
            Self::InteractionsUrl => "unsupported speech address",
            Self::ModelsUrl => "unsupported models address",
        })
    }
}

impl std::error::Error for EndpointError {}

impl Endpoint {
    /// The real Gemini service.
    pub fn google() -> Self {
        Self {
            live_url: GOOGLE_LIVE_URL.to_owned(),
            voices_url: GOOGLE_VOICES_URL.to_owned(),
            interactions_url: Some(GOOGLE_INTERACTIONS_URL.to_owned()),
            models_url: Some(GOOGLE_MODELS_URL.to_owned()),
        }
    }

    /// Custom addresses: `wss://` and `https://`, or `ws://` and `http://`
    /// to `127.0.0.1`, `::1` or `localhost` only. Addresses with user
    /// information are refused. Speech is unavailable until
    /// [`Endpoint::with_interactions_url`] gives its address: the real
    /// service never stands in for a missing one.
    pub fn new(
        live_url: impl Into<String>,
        voices_url: impl Into<String>,
    ) -> Result<Self, EndpointError> {
        let live_url = live_url.into();
        let voices_url = voices_url.into();
        if !is_allowed(&live_url, "wss", "ws") {
            return Err(EndpointError::LiveUrl);
        }
        if !is_allowed(&voices_url, "https", "http") {
            return Err(EndpointError::VoicesUrl);
        }
        Ok(Self {
            live_url,
            voices_url,
            interactions_url: None,
            models_url: None,
        })
    }

    /// Same addresses, with speech requests sent to `url`; same rules as
    /// [`Endpoint::new`].
    pub fn with_interactions_url(mut self, url: impl Into<String>) -> Result<Self, EndpointError> {
        let url = url.into();
        if !is_allowed(&url, "https", "http") {
            return Err(EndpointError::InteractionsUrl);
        }
        self.interactions_url = Some(url);
        Ok(self)
    }

    /// Same addresses, with typed texts sent to the models under `url`; same
    /// rules as [`Endpoint::new`], and unavailable until given as well.
    pub fn with_models_url(mut self, url: impl Into<String>) -> Result<Self, EndpointError> {
        let url = url.into();
        if !is_allowed(&url, "https", "http") {
            return Err(EndpointError::ModelsUrl);
        }
        self.models_url = Some(url);
        Ok(self)
    }

    /// WebSocket URL of the Live API.
    pub fn live_url(&self) -> &str {
        &self.live_url
    }

    /// URL of the voice list.
    pub fn voices_url(&self) -> &str {
        &self.voices_url
    }

    /// URL of the speech requests, if known.
    pub fn interactions_url(&self) -> Option<&str> {
        self.interactions_url.as_deref()
    }

    /// URL the models are under, if known.
    pub fn models_url(&self) -> Option<&str> {
        self.models_url.as_deref()
    }
}

impl Default for Endpoint {
    fn default() -> Self {
        Self::google()
    }
}

/// `url` uses `secure`, or `plain` towards a loopback host.
pub(crate) fn is_allowed(url: &str, secure: &str, plain: &str) -> bool {
    let Ok(uri) = url.parse::<Uri>() else {
        return false;
    };
    let (Some(scheme), Some(authority)) = (uri.scheme_str(), uri.authority()) else {
        return false;
    };
    if authority.as_str().contains('@') {
        return false;
    }
    let host = authority.host();
    if host.is_empty() {
        return false;
    }
    if scheme.eq_ignore_ascii_case(secure) {
        return true;
    }
    scheme.eq_ignore_ascii_case(plain)
        && LOOPBACK_HOSTS
            .iter()
            .any(|loopback| host.eq_ignore_ascii_case(loopback))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: &str = "wss://example.com/ws";
    const VOICES: &str = "https://example.com/v1beta/voices";

    #[test]
    fn secure_addresses_are_accepted() {
        assert!(Endpoint::new(LIVE, VOICES).is_ok());
        assert!(Endpoint::new(GOOGLE_LIVE_URL, GOOGLE_VOICES_URL).is_ok());
    }

    #[test]
    fn clear_text_only_to_loopback() {
        for host in [
            "127.0.0.1:8080",
            "[::1]:8080",
            "localhost:8080",
            "LOCALHOST",
        ] {
            let endpoint = Endpoint::new(format!("ws://{host}/ws"), format!("http://{host}/v"));
            assert!(endpoint.is_ok(), "{host}");
        }
        assert_eq!(
            Endpoint::new("ws://example.com/ws", VOICES),
            Err(EndpointError::LiveUrl)
        );
        assert_eq!(
            Endpoint::new(LIVE, "http://example.com/v"),
            Err(EndpointError::VoicesUrl)
        );
        assert_eq!(
            Endpoint::new("ws://127.0.0.2/ws", VOICES),
            Err(EndpointError::LiveUrl)
        );
        assert_eq!(
            Endpoint::new("ws://localhost.example.com/ws", VOICES),
            Err(EndpointError::LiveUrl)
        );
    }

    #[test]
    fn the_speech_address_follows_the_same_rules() {
        let endpoint = Endpoint::new(LIVE, VOICES).unwrap();
        assert_eq!(endpoint.interactions_url(), None);
        assert_eq!(
            Endpoint::google().interactions_url(),
            Some(GOOGLE_INTERACTIONS_URL)
        );
        for url in ["http://example.com/i", "wss://example.com/i", ""] {
            assert_eq!(
                endpoint.clone().with_interactions_url(url),
                Err(EndpointError::InteractionsUrl),
                "{url}"
            );
        }
        let local = endpoint
            .with_interactions_url("http://127.0.0.1:1/i")
            .unwrap();
        assert_eq!(local.interactions_url(), Some("http://127.0.0.1:1/i"));
    }

    #[test]
    fn other_addresses_are_refused() {
        for live in [
            "",
            "not a url",
            "/relative",
            "https://example.com/ws",
            "ftp://example.com/ws",
            "wss://user@example.com/ws",
            "ws://x@127.0.0.1/ws",
        ] {
            assert_eq!(
                Endpoint::new(live, VOICES),
                Err(EndpointError::LiveUrl),
                "{live}"
            );
        }
        assert_eq!(
            Endpoint::new(LIVE, "wss://example.com/v"),
            Err(EndpointError::VoicesUrl)
        );
    }
}
