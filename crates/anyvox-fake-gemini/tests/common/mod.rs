//! A bare WebSocket client to drive the fake in tests.

#![allow(dead_code)]

use std::time::Duration;

use anyvox_fake_gemini::{FakeConfig, FakeGemini, Scenario, TimeScale};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

pub const KEY: &str = "fake-test-key";
pub const WAIT: Duration = Duration::from_secs(10);

pub type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub async fn start(scenario: Scenario, scale: TimeScale) -> FakeGemini {
    FakeGemini::start(
        FakeConfig::new(KEY)
            .with_scenario(scenario)
            .with_time_scale(scale),
    )
    .await
    .expect("fake starts")
}

pub async fn try_connect(fake: &FakeGemini, key: &str) -> Result<Ws, Error> {
    let mut request = fake.ws_url().into_client_request()?;
    request
        .headers_mut()
        .insert("x-goog-api-key", key.parse().expect("header value"));
    Ok(connect_async(request).await?.0)
}

pub async fn connect(fake: &FakeGemini) -> Ws {
    try_connect(fake, KEY).await.expect("connects")
}

/// What the server sent next.
#[derive(Debug, PartialEq)]
pub enum Frame {
    Json {
        value: Value,
        binary: bool,
    },
    Close {
        code: u16,
        reason: String,
    },
    /// Connection ended without a close frame.
    Gone,
}

impl Frame {
    pub fn json(&self) -> &Value {
        match self {
            Self::Json { value, .. } => value,
            other => panic!("expected JSON, got {other:?}"),
        }
    }

    /// Samples of an audio block, if it is one.
    pub fn audio_samples(&self) -> Option<Vec<i16>> {
        let Self::Json { value, .. } = self else {
            return None;
        };
        let data =
            value["serverContent"]["modelTurn"]["parts"][0]["inlineData"]["data"].as_str()?;
        let bytes = STANDARD.decode(data).ok()?;
        Some(
            bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| i16::from_le_bytes(*pair))
                .collect(),
        )
    }

    pub fn is_usage(&self) -> bool {
        matches!(self, Self::Json { value, .. } if value.get("usageMetadata").is_some())
    }

    pub fn is_resumption(&self) -> bool {
        matches!(self, Self::Json { value, .. } if value.get("sessionResumptionUpdate").is_some())
    }
}

pub async fn next(ws: &mut Ws) -> Frame {
    tokio::time::timeout(WAIT, next_untimed(ws))
        .await
        .expect("server answered in time")
}

pub async fn next_untimed(ws: &mut Ws) -> Frame {
    loop {
        match ws.next().await {
            Some(Ok(Message::Binary(bytes))) => {
                return Frame::Json {
                    value: serde_json::from_slice(&bytes).expect("JSON"),
                    binary: true,
                };
            }
            Some(Ok(Message::Text(text))) => {
                return Frame::Json {
                    value: serde_json::from_str(text.as_str()).expect("JSON"),
                    binary: false,
                };
            }
            Some(Ok(Message::Close(frame))) => {
                let (code, reason) = frame
                    .map(|f| (u16::from(f.code), f.reason.to_string()))
                    .unwrap_or((1005, String::new()));
                return Frame::Close { code, reason };
            }
            Some(Ok(_)) => {}
            Some(Err(_)) | None => return Frame::Gone,
        }
    }
}

/// Next frame that is not a resumption update.
pub async fn next_skipping_resumption(ws: &mut Ws) -> Frame {
    loop {
        let frame = next(ws).await;
        if !frame.is_resumption() {
            return frame;
        }
    }
}

/// Reads until a close frame or the end; returns what came before.
pub async fn until_end(ws: &mut Ws) -> (Vec<Frame>, Frame) {
    let mut seen = Vec::new();
    loop {
        match next(ws).await {
            end @ (Frame::Close { .. } | Frame::Gone) => return (seen, end),
            frame => seen.push(frame),
        }
    }
}

pub async fn send(ws: &mut Ws, message: Value) {
    ws.send(Message::Text(message.to_string().into()))
        .await
        .expect("send");
}

pub fn setup() -> Value {
    json!({
        "setup": {
            "model": "models/gemini-4-live-translate",
            "generationConfig": {
                "responseModalities": ["AUDIO"],
                "translationConfig": { "targetLanguageCode": "fr", "echoTargetLanguage": false }
            }
        }
    })
}

pub fn audio(samples: &[i16]) -> Value {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    json!({ "realtimeInput": { "audio": { "data": STANDARD.encode(bytes), "mimeType": "audio/pcm;rate=16000" } } })
}

pub fn stream_end() -> Value {
    json!({ "realtimeInput": { "audioStreamEnd": true } })
}

/// Sends `chunks` chunks of 100 ms (1 600 samples) of a constant.
pub async fn send_speech(ws: &mut Ws, chunks: usize, value: i16) {
    for _ in 0..chunks {
        send(ws, audio(&[value; 1_600])).await;
    }
}

/// Connects, sends `setup` and expects `setupComplete`.
pub async fn ready(fake: &FakeGemini) -> Ws {
    let mut ws = connect(fake).await;
    send(&mut ws, setup()).await;
    let first = next(&mut ws).await;
    assert_eq!(first.json(), &json!({ "setupComplete": {} }));
    ws
}
