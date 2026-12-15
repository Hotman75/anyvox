//! The real Gemini service with the free key of the credential vault, for
//! the quality bench (`run --free-key`). The key is read by the engine from
//! the Windows Credential Manager, like in the application; it never passes
//! through this crate's code, arguments, files or messages.

use std::io;
use std::sync::Arc;

use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::ports::active_key::{ActiveKeyCell, ActiveKeyStore};
use anyvox_core::ports::key_vault::KeyVault;
use anyvox_core::ports::secrets::SecretStore;
use anyvox_core::ports::translation::TranslationConnector;
use anyvox_gemini::{GeminiConnector, ModelCell};
use anyvox_store::CredentialSecretStore;
use tokio::runtime::Runtime;

/// Credential of the free key used by development tools.
pub const FREE_KEY_TARGET: &str = "anyvox-dev/gemini-free-key";

/// Client of the real service, alive with its runtime.
#[derive(Debug)]
pub struct RealService {
    connector: Arc<GeminiConnector>,
    vault: Arc<CredentialSecretStore>,
    active_key: ActiveKeyCell,
    // Dropped last: the client runs on it.
    _runtime: Runtime,
}

impl RealService {
    /// Fails, without reading the key's value out, if the vault holds none.
    pub fn start() -> io::Result<Self> {
        Self::start_with_model(None)
    }

    /// Like [`start`](Self::start), asking for `model` instead of the
    /// client's own.
    pub fn start_with_model(model: Option<&str>) -> io::Result<Self> {
        let vault = Arc::new(CredentialSecretStore::with_target(FREE_KEY_TARGET));
        match vault.has_key(KeySlot::Free) {
            Ok(true) => {}
            Ok(false) => {
                return Err(io::Error::other(format!(
                    "no free key in the Windows Credential Manager (target {FREE_KEY_TARGET})"
                )));
            }
            Err(code) => {
                return Err(io::Error::other(format!(
                    "the credential vault is unavailable ({})",
                    code.as_str()
                )));
            }
        }
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("anyvox-service")
            .enable_all()
            .build()?;
        let active_key = ActiveKeyCell::default();
        let store: Arc<dyn SecretStore> =
            Arc::new(ActiveKeyStore::new(vault.clone(), active_key.clone()));
        let mut connector = GeminiConnector::new(runtime.handle().clone(), store);
        if let Some(model) = model {
            connector = connector.with_model(ModelCell::new(model));
        }
        Ok(Self {
            connector: Arc::new(connector),
            vault,
            active_key,
            _runtime: runtime,
        })
    }

    /// The client, pointed at the real service.
    pub fn connector(&self) -> Arc<dyn TranslationConnector> {
        self.connector.clone()
    }

    /// The vault, with the free key in its free slot.
    pub fn key_vault(&self) -> Arc<dyn KeyVault> {
        self.vault.clone()
    }

    /// Slot the client reads its key from, set by the engine.
    pub fn active_key(&self) -> ActiveKeyCell {
        self.active_key.clone()
    }
}
