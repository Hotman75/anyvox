//! Fake voice list: `GET /v1beta/voices` with `type`, `page_size` and
//! `page_token`, answering `voices[].id` and `next_page_token` as in the
//! documentation.

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::behavior::faults::REASON_INVALID_KEY;
use crate::recorder::VoiceRequestRecord;
use crate::request_head::RequestHead;
use crate::server::{ServerState, VOICES_PATH};

/// Largest page the documentation allows.
const MAX_PAGE_SIZE: usize = 1000;
/// Custom voice added when the client does not ask for prebuilt voices only.
const CUSTOM_VOICE: &str = "voicekey_fake";

/// Answers one voice-list request, then closes the connection.
pub(crate) async fn serve(mut stream: TcpStream, head: RequestHead, state: &ServerState) {
    let mut consumed = vec![0u8; head.len];
    if stream.read_exact(&mut consumed).await.is_err() {
        return;
    }
    let config = &state.config;
    let key_accepted = head.header("x-goog-api-key") == Some(config.api_key.as_str());
    state.recorder.add_voice_request(VoiceRequestRecord {
        target: head.target.replace(config.api_key.as_str(), "<key>"),
        key_accepted,
    });
    let (status, body) = if let Some(status) = config.voices_status {
        (status, error_body(status, "Fake failure."))
    } else if !key_accepted {
        (400, error_body(400, REASON_INVALID_KEY))
    } else {
        (200, page(&head.target, config))
    };
    // A redirection points back here, so a client that follows it would
    // send the key a second time.
    let location = if (300..400).contains(&status) {
        format!("Location: {VOICES_PATH}?redirected=1\r\n")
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

/// One page of voices for `target`.
fn page(target: &str, config: &crate::server::FakeConfig) -> String {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    let param = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v)
    };
    let mut ids: Vec<&str> = config.voices.iter().map(String::as_str).collect();
    if param("type") != Some("prebuilt") {
        ids.push(CUSTOM_VOICE);
    }
    let size = param("page_size")
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(config.voices_page_size)
        .clamp(1, MAX_PAGE_SIZE);
    let start = param("page_token")
        .and_then(|t| t.strip_prefix("page-"))
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(0)
        .min(ids.len());
    let end = (start + size).min(ids.len());
    let voices: Vec<Value> = ids[start..end]
        .iter()
        .map(|id| json!({ "id": id }))
        .collect();
    let mut body = json!({ "voices": voices });
    if end < ids.len() {
        body["next_page_token"] = Value::String(format!("page-{end}"));
    }
    body.to_string()
}

/// Google API error body (`google.rpc.Status` in JSON).
fn error_body(status: u16, message: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::FakeConfig;

    #[test]
    fn pages_prebuilt_voices() {
        let config = FakeConfig::new("k");
        let first: Value =
            serde_json::from_str(&page("/v1beta/voices?type=prebuilt", &config)).unwrap();
        assert_eq!(first["voices"].as_array().unwrap().len(), 2);
        assert_eq!(first["next_page_token"], "page-2");
        let last: Value = serde_json::from_str(&page(
            "/v1beta/voices?type=prebuilt&page_token=page-2",
            &config,
        ))
        .unwrap();
        assert_eq!(last["voices"][0]["id"], "FakeVoiceC");
        assert!(last.get("next_page_token").is_none());
        let all: Value =
            serde_json::from_str(&page("/v1beta/voices?page_size=10", &config)).unwrap();
        assert_eq!(all["voices"][3]["id"], CUSTOM_VOICE);
    }
}
