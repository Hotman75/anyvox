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

/// Hosts that may be reached without TLS.
const LOOPBACK_HOSTS: [&str; 4] = ["127.0.0.1", "[::1]", "::1", "localhost"];

/// Where the client connects: the real service, or a local fake in tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    live_url: String,
    voices_url: String,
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
}

impl fmt::Display for EndpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::LiveUrl => "unsupported Live API address",
            Self::VoicesUrl => "unsupported voice-list address",
            Self::CatalogUrl => "unsupported language catalog address",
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
        }
    }

    /// Custom addresses: `wss://` and `https://`, or `ws://` and `http://`
    /// to `127.0.0.1`, `::1` or `localhost` only. Addresses with user
    /// information are refused.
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
        })
    }

    /// WebSocket URL of the Live API.
    pub fn live_url(&self) -> &str {
        &self.live_url
    }

    /// URL of the voice list.
    pub fn voices_url(&self) -> &str {
        &self.voices_url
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
