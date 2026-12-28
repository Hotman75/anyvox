//! Local server that replays recorded scenarios in place of Gemini.
//!
//! [`FakeGemini`] listens on `127.0.0.1` and speaks the subset of the Live API
//! WebSocket protocol Anyvox uses, plus the prebuilt voice list and
//! speech requests over HTTP.
//! Each connection follows a [`Scenario`]: normal translation, bursts,
//! `goAway` then cut, refused setup, invalid key, quota, abrupt drop, stall,
//! latency, no answer, endless zero blocks after `audioStreamEnd`, or the
//! replay of a recording made against the real service. Time can be
//! accelerated with [`TimeScale`] so an hour-long session fits in seconds.
//! A [`Recorder`] keeps what clients sent (never audio content, never keys).

pub mod behavior;
mod connection;
pub mod fixtures;
mod generate_content;
mod http_response;
mod interactions;
mod link;
mod recorder;
mod replay;
mod request_head;
pub mod scenario;
mod server;
mod timescale;
mod voices;
mod wire;

pub use recorder::{
    ConnectionRecord, Recorder, SpeechRequestRecord, TextRequestRecord, VoiceRequestRecord,
};
pub use scenario::Scenario;
pub use server::{FakeConfig, FakeGemini, INTERACTIONS_PATH, LIVE_PATH, MODELS_PATH, VOICES_PATH};
pub use timescale::TimeScale;
