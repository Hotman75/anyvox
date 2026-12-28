//! Shared helpers: an in-memory credential store, a runtime with a fake
//! Gemini, and event collection.

#![allow(dead_code)]

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyvox_core::config::languages::LanguageCode;
use anyvox_core::config::voices::VoiceChoice;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::notify::Notify;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use anyvox_core::ports::translation::{
    SessionConfig, SessionEvent, SessionPair, TranslationConnector,
};
use anyvox_fake_gemini::{FakeConfig, FakeGemini, Scenario, TimeScale};
use anyvox_gemini::{ClientConfig, Endpoint, GeminiConnector};
use tokio::runtime::Runtime;

pub const KEY: &str = "fake-key-for-tests";
pub const WAIT: Duration = Duration::from_secs(10);

/// Credential store in memory.
#[derive(Debug, Default)]
pub struct MemorySecrets {
    key: Mutex<Option<String>>,
    broken: bool,
}

impl MemorySecrets {
    pub fn with_key(key: &str) -> Arc<Self> {
        Arc::new(Self {
            key: Mutex::new(Some(key.to_owned())),
            broken: false,
        })
    }

    pub fn empty() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn broken() -> Arc<Self> {
        Arc::new(Self {
            key: Mutex::new(None),
            broken: true,
        })
    }
}

impl SecretStore for MemorySecrets {
    fn load_api_key(&self) -> Result<Option<ApiKey>, ErrorCode> {
        if self.broken {
            return Err(ErrorCode::SecretStoreUnavailable);
        }
        Ok(self.key.lock().unwrap().clone().and_then(ApiKey::new))
    }

    fn save_api_key(&self, key: &ApiKey) -> Result<(), ErrorCode> {
        *self.key.lock().unwrap() = Some(key.expose().to_owned());
        Ok(())
    }

    fn delete_api_key(&self) -> Result<(), ErrorCode> {
        *self.key.lock().unwrap() = None;
        Ok(())
    }
}

/// A runtime and a fake server on it.
pub struct Harness {
    pub runtime: Runtime,
    pub fake: FakeGemini,
}

impl Harness {
    pub fn start(scenario: Scenario, scale: TimeScale) -> Self {
        Self::with_config(
            FakeConfig::new(KEY)
                .with_scenario(scenario)
                .with_time_scale(scale),
        )
    }

    pub fn with_config(config: FakeConfig) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime");
        let fake = runtime.block_on(FakeGemini::start(config)).expect("fake");
        Self { runtime, fake }
    }

    pub fn endpoint(&self) -> Endpoint {
        Endpoint::new(self.fake.ws_url(), self.fake.voices_url())
            .and_then(|endpoint| endpoint.with_interactions_url(self.fake.interactions_url()))
            .and_then(|endpoint| endpoint.with_models_url(self.fake.models_url()))
            .expect("loopback endpoint")
    }

    pub fn connector(&self, secrets: Arc<dyn SecretStore>) -> GeminiConnector {
        GeminiConnector::new(self.runtime.handle().clone(), secrets)
            .with_endpoint(self.endpoint())
            .with_config(fast_config())
    }

    pub fn open(&self, secrets: Arc<dyn SecretStore>) -> Session {
        Session::new(self.connector(secrets).open(&session_config()))
    }
}

pub fn fast_config() -> ClientConfig {
    ClientConfig {
        connect_timeout: Duration::from_secs(3),
        setup_timeout: Duration::from_secs(1),
        close_timeout: Duration::from_millis(500),
        ..ClientConfig::default()
    }
}

pub fn session_config() -> SessionConfig {
    SessionConfig {
        target_language: LanguageCode::new("fr").unwrap(),
        voice: VoiceChoice::Reproduced,
    }
}

/// An open session whose events wake the test thread.
pub struct Session {
    pub pair: SessionPair,
    wake: mpsc::Receiver<()>,
}

impl Session {
    pub fn new(mut pair: SessionPair) -> Self {
        let (sender, wake) = mpsc::channel();
        let sender = Mutex::new(sender);
        pair.rx.set_notify(Notify::new(move || {
            let _ = sender.lock().unwrap().send(());
        }));
        Self { pair, wake }
    }

    /// Next event, waiting up to [`WAIT`].
    pub fn next(&mut self) -> SessionEvent {
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(event) = self.pair.rx.try_recv() {
                return event;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "no session event in time");
            let _ = self.wake.recv_timeout(left.min(Duration::from_millis(50)));
        }
    }

    /// Events until `Closed`, which is returned last.
    pub fn until_closed(&mut self) -> Vec<SessionEvent> {
        let mut events = Vec::new();
        loop {
            let event = self.next();
            let closed = matches!(event, SessionEvent::Closed(_));
            events.push(event);
            if closed {
                return events;
            }
        }
    }

    /// Waits for `Ready`, failing on anything else.
    pub fn ready(&mut self) {
        assert_eq!(self.next(), SessionEvent::Ready);
    }

    /// Nothing more arrives within `quiet`.
    pub fn assert_silent(&mut self, quiet: Duration) {
        std::thread::sleep(quiet);
        assert_eq!(self.pair.rx.try_recv(), None);
    }
}

/// Polls `condition` until it holds or [`WAIT`] passes.
pub fn eventually(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + WAIT;
    while !condition() {
        assert!(Instant::now() < deadline, "condition not met in time");
        std::thread::sleep(Duration::from_millis(10));
    }
}
