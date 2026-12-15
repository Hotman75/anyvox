//! [`TranslationConnector`] over the Gemini Live API.

use std::fmt;
use std::sync::Arc;

use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::translation::{SessionConfig, SessionPair, TranslationConnector};
use tokio::runtime::Handle;

use crate::config::ClientConfig;
use crate::endpoint::Endpoint;
use crate::model_cell::ModelCell;
use crate::session::{GeminiSessionRx, GeminiSessionTx, Shared, TaskContext, run};

/// Opens Gemini translation sessions on a Tokio runtime.
///
/// The runtime needs I/O and time enabled. The key is read from `secrets`
/// on every `open`, so a newly stored key is used by the next session.
pub struct GeminiConnector {
    runtime: Handle,
    secrets: Arc<dyn SecretStore>,
    endpoint: Endpoint,
    config: ClientConfig,
    model: Option<ModelCell>,
}

impl GeminiConnector {
    /// Connector to the real service with default settings.
    pub fn new(runtime: Handle, secrets: Arc<dyn SecretStore>) -> Self {
        Self {
            runtime,
            secrets,
            endpoint: Endpoint::google(),
            config: ClientConfig::default(),
            model: None,
        }
    }

    /// Same connector, each session asking for the model `model` names when
    /// it opens instead of the configuration's.
    pub fn with_model(mut self, model: ModelCell) -> Self {
        self.model = Some(model);
        self
    }

    /// Same connector targeting `endpoint`.
    pub fn with_endpoint(mut self, endpoint: Endpoint) -> Self {
        self.endpoint = endpoint;
        self
    }

    /// Same connector with `config`.
    pub fn with_config(mut self, config: ClientConfig) -> Self {
        self.config = config;
        self
    }
}

impl fmt::Debug for GeminiConnector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeminiConnector")
            .field("endpoint", &self.endpoint)
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl TranslationConnector for GeminiConnector {
    fn open(&self, config: &SessionConfig) -> SessionPair {
        let shared = Arc::new(Shared::new(self.config.event_queue_audio));
        let (queue, outgoing) = tokio::sync::mpsc::channel(self.config.send_queue_chunks.max(1));
        log::info!("gemini: opening a session");
        let mut client = self.config.clone();
        if let Some(model) = &self.model {
            client.model = model.name();
        }
        self.runtime.spawn(run(TaskContext {
            secrets: Arc::clone(&self.secrets),
            endpoint: self.endpoint.clone(),
            config: client,
            model: self.model.clone(),
            session: config.clone(),
            shared: Arc::clone(&shared),
            outgoing,
        }));
        SessionPair {
            tx: Box::new(GeminiSessionTx::new(Arc::clone(&shared), queue)),
            rx: Box::new(GeminiSessionRx::new(shared)),
        }
    }
}
