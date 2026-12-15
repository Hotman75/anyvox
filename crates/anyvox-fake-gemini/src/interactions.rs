//! Fake speech: `POST /v1beta/interactions` answers a short tone, in the
//! documented shape (`steps[]` of type `model_output`, `content[]` of type
//! `audio`, WAV in base64).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

use crate::behavior::faults::REASON_INVALID_KEY;
use crate::http_response::{error_body, respond};
use crate::recorder::SpeechRequestRecord;
use crate::request_head::RequestHead;
use crate::server::{FakeConfig, INTERACTIONS_PATH, ServerState};

/// Largest request body read.
const MAX_BODY: usize = 64 * 1024;
/// Documented sample rate of the answers.
const SAMPLE_RATE: u32 = 24_000;
/// Length of the tone: 100 ms.
const TONE_SAMPLES: u32 = SAMPLE_RATE / 10;

/// Answers one speech request, then closes the connection.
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
    let config = &state.config;
    let key_accepted = head.header("x-goog-api-key") == Some(config.api_key.as_str());
    let text = |pointer: &str| {
        let value = request.pointer(pointer).and_then(Value::as_str);
        value.unwrap_or_default().to_owned()
    };
    let record = SpeechRequestRecord {
        model: text("/model"),
        voice: text("/generation_config/speech_config/0/voice"),
        text_chars: text("/input/0/content/0/text").chars().count(),
        key_accepted,
    };
    let (status, body) = answer(config, &record);
    state.recorder.add_speech_request(record);
    respond(&mut stream, status, INTERACTIONS_PATH, &body).await;
}

fn answer(config: &FakeConfig, record: &SpeechRequestRecord) -> (u16, String) {
    if let Some(status) = config.interactions_status {
        return (status, error_body(status, "Fake failure."));
    }
    if !record.key_accepted {
        return (400, error_body(400, REASON_INVALID_KEY));
    }
    if record.text_chars == 0 || !config.voices.contains(&record.voice) {
        return (400, error_body(400, "Invalid argument."));
    }
    let body = json!({
        "steps": [{
            "type": "model_output",
            "content": [{ "type": "audio", "data": STANDARD.encode(tone()) }],
        }],
    });
    (200, body.to_string())
}

/// A soft square tone in a WAV file: mono, 16-bit PCM.
fn tone() -> Vec<u8> {
    let size = TONE_SAMPLES * 2;
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + size).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(SAMPLE_RATE.to_le_bytes());
    wav.extend((SAMPLE_RATE * 2).to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(size.to_le_bytes());
    for index in 0..TONE_SAMPLES {
        let sample: i16 = if (index / 30) % 2 == 0 { 2_000 } else { -2_000 };
        wav.extend(sample.to_le_bytes());
    }
    wav
}
