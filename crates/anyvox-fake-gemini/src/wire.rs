//! JSON messages on the wire, in the shapes recorded from the real service.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

/// MIME type of the output audio (observed).
const OUTPUT_MIME: &str = "audio/pcm;rate=24000";

/// `{"setupComplete":{}}` (observed).
pub(crate) fn setup_complete() -> String {
    json!({ "setupComplete": {} }).to_string()
}

/// One block of translated audio, PCM16 little-endian at 24 kHz.
pub(crate) fn audio(samples: &[i16]) -> String {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    json!({
        "serverContent": {
            "modelTurn": {
                "parts": [ { "inlineData": { "data": STANDARD.encode(bytes), "mimeType": OUTPUT_MIME } } ]
            }
        }
    })
    .to_string()
}

/// A usage report, per message (observed shape).
pub(crate) fn usage(input_tokens: u64, output_tokens: u64) -> String {
    json!({
        "serverContent": {},
        "usageMetadata": {
            "promptTokenCount": input_tokens,
            "promptTokensDetails": [ { "modality": "AUDIO", "tokenCount": input_tokens } ],
            "responseTokenCount": output_tokens,
            "responseTokensDetails": [ { "modality": "AUDIO", "tokenCount": output_tokens } ],
            "totalTokenCount": input_tokens + output_tokens
        }
    })
    .to_string()
}

/// A piece of the words spoken (observed shape).
pub(crate) fn input_transcription(text: &str) -> String {
    json!({ "serverContent": { "inputTranscription": { "text": text } } }).to_string()
}

/// A piece of their translation (observed shape).
pub(crate) fn output_transcription(text: &str) -> String {
    json!({ "serverContent": { "outputTranscription": { "text": text } } }).to_string()
}

/// `goAway` with its `timeLeft` text.
pub(crate) fn go_away(time_left: &str) -> String {
    json!({ "goAway": { "timeLeft": time_left } }).to_string()
}

/// Spontaneous `sessionResumptionUpdate` (observed), with a fake handle.
pub(crate) fn resumption_update(count: u64) -> String {
    json!({
        "sessionResumptionUpdate": { "newHandle": format!("fake-handle-{count}"), "resumable": true }
    })
    .to_string()
}

/// A message sent by the client.
#[derive(Debug, PartialEq)]
pub(crate) enum ClientMessage {
    /// `setup`, kept whole (it holds no audio and no key).
    Setup(Value),
    /// `realtimeInput.audio`, decoded to PCM16 samples.
    Audio(Vec<i16>),
    /// `realtimeInput.audioStreamEnd`.
    AudioStreamEnd,
    /// Anything the fake cannot read.
    Invalid,
}

/// Parses a client text or binary payload.
pub(crate) fn parse_client(payload: &[u8]) -> ClientMessage {
    let Ok(Value::Object(map)) = serde_json::from_slice::<Value>(payload) else {
        return ClientMessage::Invalid;
    };
    if map.len() != 1 {
        return ClientMessage::Invalid;
    }
    if let Some(setup) = map.get("setup") {
        return ClientMessage::Setup(setup.clone());
    }
    let Some(input) = map.get("realtimeInput") else {
        return ClientMessage::Invalid;
    };
    if input.get("audioStreamEnd").and_then(Value::as_bool) == Some(true) {
        return ClientMessage::AudioStreamEnd;
    }
    let Some(audio) = input.get("audio") else {
        return ClientMessage::Invalid;
    };
    if audio.get("mimeType").and_then(Value::as_str) != Some("audio/pcm;rate=16000") {
        return ClientMessage::Invalid;
    }
    let Some(Ok(bytes)) = audio
        .get("data")
        .and_then(Value::as_str)
        .map(|data| STANDARD.decode(data))
    else {
        return ClientMessage::Invalid;
    };
    if bytes.len() % 2 != 0 {
        return ClientMessage::Invalid;
    }
    ClientMessage::Audio(
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| i16::from_le_bytes(*pair))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_client_messages() {
        let audio =
            br#"{"realtimeInput":{"audio":{"data":"AQACAA==","mimeType":"audio/pcm;rate=16000"}}}"#;
        assert_eq!(parse_client(audio), ClientMessage::Audio(vec![1, 2]));
        assert_eq!(
            parse_client(br#"{"realtimeInput":{"audioStreamEnd":true}}"#),
            ClientMessage::AudioStreamEnd
        );
        assert!(matches!(
            parse_client(br#"{"setup":{"model":"m"}}"#),
            ClientMessage::Setup(_)
        ));
        assert_eq!(parse_client(b"not json"), ClientMessage::Invalid);
        assert_eq!(
            parse_client(br#"{"clientContent":{}}"#),
            ClientMessage::Invalid
        );
    }

    #[test]
    fn usage_has_recorded_shape() {
        let value: Value = serde_json::from_str(&usage(25, 25)).unwrap();
        assert_eq!(value["usageMetadata"]["totalTokenCount"], 50);
        assert!(value["serverContent"].as_object().unwrap().is_empty());
    }
}
