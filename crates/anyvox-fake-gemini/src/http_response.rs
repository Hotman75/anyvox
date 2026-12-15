//! Plain HTTP answers shared by the voice list and the speech requests.

use serde_json::json;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

/// Sends `body` with `status`, then closes the connection. A redirection
/// points back to `path`, so a client that follows it would send the key a
/// second time.
pub(crate) async fn respond(stream: &mut TcpStream, status: u16, path: &str, body: &str) {
    let location = if (300..400).contains(&status) {
        format!("Location: {path}?redirected=1\r\n")
    } else {
        String::new()
    };
    let response = format!(
        "HTTP/1.1 {status} {}\r\n{location}Content-Type: application/json; charset=UTF-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        reason_phrase(status),
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// Google API error body (`google.rpc.Status` in JSON).
pub(crate) fn error_body(status: u16, message: &str) -> String {
    json!({ "error": { "code": status, "message": message } }).to_string()
}

fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    }
}
