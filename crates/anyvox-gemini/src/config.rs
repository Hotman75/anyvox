//! Tunable limits of the client.

use std::time::Duration;

/// Model of the Live Translate API.
const DEFAULT_MODEL: &str = "models/gemini-4-live-translate";
/// Model translating typed texts; its prices are in `data/pricing.json`, to be
/// changed together.
const DEFAULT_TEXT_MODEL: &str = "gemini-3.5-flash-lite";
/// Speech model saying the voice previews.
const DEFAULT_PREVIEW_MODEL: &str = "gemini-3.8-flash-tts";

/// Client settings. The defaults suit the real service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientConfig {
    /// Model name sent in `setup`.
    pub model: String,
    /// Longest wait for the TCP, TLS and WebSocket handshakes.
    pub connect_timeout: Duration,
    /// Longest wait for `setupComplete` after `setup`.
    pub setup_timeout: Duration,
    /// Longest duration of a local close: sending the close frame and
    /// waiting for the server's answer.
    pub close_timeout: Duration,
    /// Longest wait for one outgoing frame to be written to the socket.
    pub send_timeout: Duration,
    /// Longest silence of the server, counted from the first frame sent
    /// since its last message, before the connection counts as lost. Only
    /// armed while sent data is unanswered, so a session at rest is never
    /// cut. Observed: the service sends a message about every second while
    /// it receives audio.
    pub response_timeout: Duration,
    /// Outgoing messages (audio chunks, end of stream) queued at most.
    pub send_queue_chunks: usize,
    /// Received audio blocks waiting for the core at most; newer blocks are
    /// dropped (and counted) beyond that. Other events are never dropped.
    pub event_queue_audio: usize,
    /// Longest duration of one voice-list request.
    pub http_timeout: Duration,
    /// Model translating typed texts.
    pub text_model: String,
    /// Longest duration of one typed-text request.
    pub text_timeout: Duration,
    /// Model saying the voice previews.
    pub preview_model: String,
    /// Longest duration of one voice-preview request.
    pub preview_timeout: Duration,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            model: DEFAULT_MODEL.to_owned(),
            connect_timeout: Duration::from_secs(10),
            setup_timeout: Duration::from_secs(10),
            close_timeout: Duration::from_secs(2),
            send_timeout: Duration::from_secs(5),
            response_timeout: Duration::from_secs(30),
            send_queue_chunks: 64,
            event_queue_audio: 256,
            http_timeout: Duration::from_secs(15),
            text_model: DEFAULT_TEXT_MODEL.to_owned(),
            text_timeout: Duration::from_secs(10),
            preview_model: DEFAULT_PREVIEW_MODEL.to_owned(),
            preview_timeout: Duration::from_secs(15),
        }
    }
}
