//! Fake text model: `POST /v1beta/models/{model}:generateContent` answers
//! the message between brackets, in the documented shape.

use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

use crate::behavior::faults::REASON_INVALID_KEY;
use crate::http_response::{error_body, respond};
use crate::recorder::TextRequestRecord;
use crate::request_head::RequestHead;
use crate::server::{FakeConfig, MODELS_PATH, ServerState};

/// Largest request body read.
const MAX_BODY: usize = 64 * 1024;
/// Message this fake declines to answer.
const BLOCKED: &str = "blocked";

/// Answers one request, then closes the connection.
pub(crate) async fn serve(mut stream: TcpStream, head: RequestHead, state: &ServerState) {
    let length = head
        .header("content-length")
        .and_then(|length| length.parse::<usize>().ok())
        .unwrap_or(0)
        .min(MAX_BODY);
    let mut consumed = vec![0u8; head.len + length];
    if stream.read_exact(&mut consumed).await.is_err() {
        return;
    }
    let request = serde_json::from_slice(&consumed[head.len..]).unwrap_or(Value::Null);
    let text = request
        .pointer("/contents/0/parts/0/text")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let config = &state.config;
    let record = TextRequestRecord {
        model: model(head.path()).to_owned(),
        text_chars: text.chars().count(),
        key_accepted: head.header("x-goog-api-key") == Some(config.api_key.as_str()),
    };
    let (status, body) = answer(config, &record, text);
    state.recorder.add_text_request(record);
    respond(&mut stream, status, MODELS_PATH, &body).await;
}

/// Model named by `path`; empty when it asks for something else.
fn model(path: &str) -> &str {
    path.strip_prefix(MODELS_PATH)
        .and_then(|path| path.strip_prefix('/'))
        .and_then(|path| path.strip_suffix(":generateContent"))
        .unwrap_or_default()
}

fn answer(config: &FakeConfig, record: &TextRequestRecord, text: &str) -> (u16, String) {
    match config.text_status {
        Some(429) => {
            let message = "You exceeded your current quota.\nPlease retry in 41.9s.";
            return (429, error_body(429, message));
        }
        Some(status) => return (status, error_body(status, "Fake failure.")),
        None => {}
    }
    if !record.key_accepted {
        return (400, error_body(400, REASON_INVALID_KEY));
    }
    if record.model.is_empty() || text.is_empty() {
        return (400, error_body(400, "Invalid argument."));
    }
    let usage = json!({
        "promptTokenCount": 90,
        "candidatesTokenCount": 5,
        "thoughtsTokenCount": 2,
        "totalTokenCount": 97,
    });
    let body = if text == BLOCKED {
        json!({ "promptFeedback": { "blockReason": "SAFETY" }, "usageMetadata": usage })
    } else {
        json!({
            "candidates": [{
                "content": { "role": "model", "parts": [{ "text": format!("[{text}]\n") }] },
                "finishReason": "STOP",
            }],
            "usageMetadata": usage,
        })
    };
    (200, body.to_string())
}
