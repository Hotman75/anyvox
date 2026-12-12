//! Reads the HTTP request head without consuming it, to route a connection
//! to the WebSocket endpoint or to the voice list.

use std::fmt;
use std::time::Duration;

use tokio::net::TcpStream;
use tokio::time::{Instant, sleep};

/// Largest request head accepted.
const MAX_HEAD: usize = 16 * 1024;
/// Longest wait for a complete head.
const HEAD_TIMEOUT: Duration = Duration::from_secs(5);
/// Pause between two looks while the head is incomplete.
const RETRY: Duration = Duration::from_millis(2);
/// Headers whose value `Debug` hides (names in lower case).
const SECRET_HEADERS: [&str; 2] = ["x-goog-api-key", "authorization"];

/// Request line and headers of an HTTP request.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct RequestHead {
    /// Request target: path and query.
    pub(crate) target: String,
    /// Headers, names in lower case.
    pub(crate) headers: Vec<(String, String)>,
    /// Size of the head in bytes, blank line included.
    pub(crate) len: usize,
}

impl RequestHead {
    /// Path without the query.
    pub(crate) fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or("")
    }

    /// Value of header `name` (lower case).
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

impl fmt::Debug for RequestHead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let headers: Vec<(&str, &str)> = self
            .headers
            .iter()
            .map(|(name, value)| {
                let shown = if SECRET_HEADERS.contains(&name.as_str()) {
                    "<redacted>"
                } else {
                    value.as_str()
                };
                (name.as_str(), shown)
            })
            .collect();
        f.debug_struct("RequestHead")
            .field("target", &self.target)
            .field("headers", &headers)
            .field("len", &self.len)
            .finish()
    }
}

/// Waits for a complete head on `stream` and parses it, leaving the bytes in
/// place. `None` if the peer closed, timed out or sent something else.
pub(crate) async fn peek(stream: &TcpStream) -> Option<RequestHead> {
    let deadline = Instant::now() + HEAD_TIMEOUT;
    let mut buf = vec![0u8; MAX_HEAD];
    loop {
        let read = tokio::time::timeout_at(deadline, stream.peek(&mut buf))
            .await
            .ok()?
            .ok()?;
        if read == 0 {
            return None;
        }
        if let Some(end) = find_end(&buf[..read]) {
            return parse(&buf[..end]);
        }
        if read == buf.len() || Instant::now() >= deadline {
            return None;
        }
        sleep(RETRY).await;
    }
}

fn find_end(bytes: &[u8]) -> Option<usize> {
    bytes
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|i| i + 4)
}

fn parse(head: &[u8]) -> Option<RequestHead> {
    let text = std::str::from_utf8(head).ok()?;
    let mut lines = text.split("\r\n");
    let mut request_line = lines.next()?.split(' ');
    let _method = request_line.next()?;
    let target = request_line.next()?.to_owned();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    Some(RequestHead {
        target,
        headers,
        len: head.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_head() {
        let raw =
            b"GET /v1beta/voices?type=prebuilt HTTP/1.1\r\nHost: x\r\nX-Goog-Api-Key: k\r\n\r\n";
        let end = find_end(raw).unwrap();
        let head = parse(&raw[..end]).unwrap();
        assert_eq!(head.path(), "/v1beta/voices");
        assert_eq!(head.header("x-goog-api-key"), Some("k"));
        assert_eq!(head.len, raw.len());
    }

    #[test]
    fn debug_hides_the_key() {
        let raw = b"GET / HTTP/1.1\r\nX-Goog-Api-Key: secret-value\r\nHost: x\r\n\r\n";
        let head = parse(raw).unwrap();
        let shown = format!("{head:?}");
        assert!(!shown.contains("secret-value"));
        assert!(shown.contains("x-goog-api-key"));
        assert!(shown.contains("\"host\", \"x\""));
    }
}
