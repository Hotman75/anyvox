//! Opens the WebSocket: TLS, upgrade with the key header, and
//! classification of refusals.

use std::time::Duration;

use anyvox_core::ports::secrets::ApiKey;
use anyvox_core::session::close_reason::CloseReason;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Error;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::{
    Connector, MaybeTlsStream, WebSocketStream, connect_async_tls_with_config,
};

use crate::protocol::close::classify_http;
use crate::tls;

/// Header carrying the API key (never the URL).
pub(crate) const KEY_HEADER: &str = "x-goog-api-key";

/// An open WebSocket to the service.
pub(crate) type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Connects to `url` with `key`, within `timeout`. The key is wiped as
/// soon as the request's header holds its copy, before connecting.
pub(crate) async fn connect(
    url: &str,
    key: ApiKey,
    timeout: Duration,
) -> Result<Socket, CloseReason> {
    let header = key_header(&key);
    drop(key);
    let mut request = url
        .into_client_request()
        .map_err(|_| CloseReason::Protocol)?;
    request.headers_mut().insert(KEY_HEADER, header?);
    let Some(tls) = tls::client_config() else {
        log::warn!("gemini: TLS settings unavailable");
        return Err(CloseReason::Network);
    };
    let connecting =
        connect_async_tls_with_config(request, None, true, Some(Connector::Rustls(tls)));
    match tokio::time::timeout(timeout, connecting).await {
        Err(_) => {
            // Hypothesis, not checked against the service: a connection
            // that does not even complete within `timeout` most likely
            // means no network, hence `Offline` rather than `Network`.
            log::warn!("gemini: connection timed out");
            Err(CloseReason::Offline)
        }
        Ok(Ok((socket, _))) => Ok(socket),
        Ok(Err(error)) => {
            let reason = classify_error(&error);
            log::warn!("gemini: connection refused or failed ({reason:?})");
            Err(reason)
        }
    }
}

/// The key as a header value marked sensitive (hidden from `Debug`).
///
/// `HeaderValue` copies the key into its own `Bytes` buffer, and the HTTP
/// and WebSocket clients copy it again into their write buffers. None of
/// these copies can be wiped: they are freed, not zeroed, when the request
/// is done. Only `ApiKey` itself is under this crate's control.
pub(crate) fn key_header(key: &ApiKey) -> Result<HeaderValue, CloseReason> {
    sensitive_header(key.expose())
}

/// `text` as a sensitive header value; a text no header can carry is a
/// rejected key.
fn sensitive_header(text: &str) -> Result<HeaderValue, CloseReason> {
    let mut value = HeaderValue::from_str(text).map_err(|_| CloseReason::KeyRejected)?;
    value.set_sensitive(true);
    Ok(value)
}

fn classify_error(error: &Error) -> CloseReason {
    match error {
        Error::Http(response) => {
            let body = response
                .body()
                .as_deref()
                .map(String::from_utf8_lossy)
                .unwrap_or_default();
            classify_http(response.status().as_u16(), &body)
        }
        Error::Url(_) => CloseReason::Protocol,
        Error::Io(error) => classify_io(error.kind()),
        _ => CloseReason::Network,
    }
}

/// A connection that could not be made: refused or reset by the far end
/// means the service host answered; anything else (name not resolved, no
/// route, timeout) means no way to reach it.
fn classify_io(kind: std::io::ErrorKind) -> CloseReason {
    use std::io::ErrorKind;
    match kind {
        ErrorKind::ConnectionRefused
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted => CloseReason::ServiceUnavailable,
        _ => CloseReason::Offline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_header_is_hidden_from_debug() {
        let key = ApiKey::new("secret-key-value").unwrap();
        let value = key_header(&key).unwrap();
        assert!(value.is_sensitive());
        assert!(!format!("{value:?}").contains("secret"));
    }

    #[test]
    fn refused_connection_is_an_unavailable_service() {
        use std::io::ErrorKind;
        assert_eq!(
            classify_io(ErrorKind::ConnectionRefused),
            CloseReason::ServiceUnavailable
        );
        assert_eq!(classify_io(ErrorKind::NotFound), CloseReason::Offline);
        assert_eq!(classify_io(ErrorKind::TimedOut), CloseReason::Offline);
        assert_eq!(classify_io(ErrorKind::Other), CloseReason::Offline);
    }

    #[test]
    fn unusable_key_is_rejected_without_echo() {
        assert_eq!(sensitive_header("bad\nkey"), Err(CloseReason::KeyRejected));
    }
}
