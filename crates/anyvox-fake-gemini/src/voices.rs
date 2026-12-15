//! Fake voice list: `GET /v1beta/voices` with `type`, `page_size` and
//! `page_token`, answering `voices[]` and `next_page_token` as in the
//! documentation. The details of each voice are made up from its position.

use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

use crate::behavior::faults::REASON_INVALID_KEY;
use crate::http_response::{error_body, respond};
use crate::recorder::VoiceRequestRecord;
use crate::request_head::RequestHead;
use crate::server::{ServerState, VOICES_PATH};

/// Largest page the documentation allows.
const MAX_PAGE_SIZE: usize = 1000;
/// Custom voice added when the client does not ask for prebuilt voices only.
const CUSTOM_VOICE: &str = "voicekey_fake";
/// Made-up details, each cycled over the list.
const GENDERS: [&str; 3] = ["female", "male", "neutral"];
const LANGUAGES: [(&str, &str); 2] = [("en-US", "american"), ("fr-FR", "parisian")];
const PITCHES: [&str; 2] = ["low", "high"];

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
    respond(&mut stream, status, VOICES_PATH, &body).await;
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
        .enumerate()
        .map(|(offset, id)| voice(start + offset, id))
        .collect();
    let mut body = json!({ "voices": voices });
    if end < ids.len() {
        body["next_page_token"] = Value::String(format!("page-{end}"));
    }
    body.to_string()
}

/// Voice `id`, at `index` in the list, with made-up details.
fn voice(index: usize, id: &str) -> Value {
    let (language, accent) = LANGUAGES[index % LANGUAGES.len()];
    json!({
        "id": id,
        "display_name": format!("{id} (fake)"),
        "language_code": language,
        "accent": accent,
        "gender": GENDERS[index % GENDERS.len()],
        "pitch": PITCHES[index % PITCHES.len()],
        "description": format!("Made-up voice number {}.", index + 1),
    })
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
        assert_eq!(last["voices"][0]["gender"], "neutral");
        assert!(last.get("next_page_token").is_none());
        let all: Value =
            serde_json::from_str(&page("/v1beta/voices?page_size=10", &config)).unwrap();
        assert_eq!(all["voices"][3]["id"], CUSTOM_VOICE);
    }
}
