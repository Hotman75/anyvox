//! Local translation service: the fake Gemini server on `127.0.0.1` and the
//! real Gemini client pointed at it. The real service is never contacted.

use std::io;
use std::sync::Arc;
use std::time::Duration;

use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::translation::TranslationConnector;
use anyvox_fake_gemini::{ConnectionRecord, FakeConfig, FakeGemini, Scenario};
use anyvox_gemini::{Endpoint, GeminiConnector};
use anyvox_testkit::memory_secrets::MemorySecretStore;
use tokio::runtime::Runtime;

/// Key shared by the client and the fake server. Not a secret: the fake
/// only checks that the client sends it.
const LOCAL_KEY: &str = "local-fake-server-key";

/// Fake server and client, alive together.
#[derive(Debug)]
pub struct LocalService {
    fake: Option<FakeGemini>,
    connector: Arc<GeminiConnector>,
    secrets: Arc<MemorySecretStore>,
    // Dropped last: the server and the client run on it.
    runtime: Runtime,
}

impl LocalService {
    /// Starts the fake server, adding `latency` to its answers if set.
    pub fn start(latency: Option<Duration>) -> io::Result<Self> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("anyvox-service")
            .enable_all()
            .build()?;
        let scenario = latency.map_or_else(Scenario::normal, Scenario::latency);
        let fake = runtime.block_on(FakeGemini::start(
            FakeConfig::new(LOCAL_KEY).with_scenario(scenario),
        ))?;
        let endpoint = Endpoint::new(fake.ws_url(), fake.voices_url()).map_err(io::Error::other)?;
        let secrets = Arc::new(
            MemorySecretStore::with_key(LOCAL_KEY)
                .ok_or_else(|| io::Error::other("invalid local key"))?,
        );
        let store: Arc<dyn SecretStore> = secrets.clone();
        let connector =
            Arc::new(GeminiConnector::new(runtime.handle().clone(), store).with_endpoint(endpoint));
        Ok(Self {
            fake: Some(fake),
            connector,
            secrets,
            runtime,
        })
    }

    /// The client, pointed at the fake server.
    pub fn connector(&self) -> Arc<dyn TranslationConnector> {
        self.connector.clone()
    }

    /// Credential store holding the local key.
    pub fn secrets(&self) -> Arc<dyn SecretStore> {
        self.secrets.clone()
    }

    /// Connections the fake server received so far.
    pub fn connections(&self) -> Vec<ConnectionRecord> {
        self.fake
            .as_ref()
            .map(|fake| fake.recorder().connections())
            .unwrap_or_default()
    }
}

impl Drop for LocalService {
    fn drop(&mut self) {
        // Stop the server's tasks from within their runtime.
        let _guard = self.runtime.enter();
        self.fake = None;
    }
}
