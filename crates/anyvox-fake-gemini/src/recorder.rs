//! What clients sent to the fake, for assertions. Never audio content and
//! never the key: only counts, the `setup` message and whether the key
//! matched.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

/// One WebSocket connection, as seen by the fake.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConnectionRecord {
    /// Request path of the upgrade.
    pub path: String,
    /// An `x-goog-api-key` header was present.
    pub key_present: bool,
    /// The key matched the one the fake expects.
    pub key_accepted: bool,
    /// The key appeared in the request URL (it never should).
    pub key_in_url: bool,
    /// Every `setup` message received, in order.
    pub setups: Vec<Value>,
    /// Number of audio messages.
    pub audio_messages: usize,
    /// Total PCM16 samples received.
    pub audio_samples: usize,
    /// Number of `audioStreamEnd` messages.
    pub stream_ends: usize,
    /// Messages the fake could not read.
    pub invalid_messages: usize,
    /// Close code sent by the client, if it closed.
    pub client_close: Option<u16>,
}

/// One request for the voice list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VoiceRequestRecord {
    /// Request path and query.
    pub target: String,
    /// The key matched the one the fake expects.
    pub key_accepted: bool,
}

#[derive(Debug, Default)]
struct Inner {
    connections: Vec<ConnectionRecord>,
    voice_requests: Vec<VoiceRequestRecord>,
}

/// Shared log of client activity. Cloning shares the same log.
#[derive(Clone, Debug, Default)]
pub struct Recorder(Arc<Mutex<Inner>>);

impl Recorder {
    /// Every WebSocket connection so far.
    pub fn connections(&self) -> Vec<ConnectionRecord> {
        self.lock().connections.clone()
    }

    /// Every voice-list request so far.
    pub fn voice_requests(&self) -> Vec<VoiceRequestRecord> {
        self.lock().voice_requests.clone()
    }

    pub(crate) fn add_connection(&self, record: ConnectionRecord) -> usize {
        let mut inner = self.lock();
        inner.connections.push(record);
        inner.connections.len() - 1
    }

    pub(crate) fn update(&self, id: usize, change: impl FnOnce(&mut ConnectionRecord)) {
        if let Some(record) = self.lock().connections.get_mut(id) {
            change(record);
        }
    }

    pub(crate) fn add_voice_request(&self, record: VoiceRequestRecord) {
        self.lock().voice_requests.push(record);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
