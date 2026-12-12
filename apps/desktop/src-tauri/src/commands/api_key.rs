//! API key: goes from the interface to the credential store, never back.
//! The interface only learns whether a key is stored.

use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::reply::Reply;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use anyvox_core::ports::voice_catalog::VoiceCatalog;

use crate::error::ShellError;
use crate::key_check;
use crate::shell::Shell;

/// Stores `key` in the credential store (through the engine). A blank key
/// fails with `api_key_missing`, one that is not printable ASCII with
/// `api_key_rejected`; the text is wiped either way. Whether the store
/// succeeded arrives as an event (`apiKeyPresenceChanged` or `error`).
pub fn set_api_key(shell: &Shell, key: String) -> Result<(), ShellError> {
    let key = ApiKey::parse(key)?;
    shell.send(EngineCommand::SetApiKey(key))
}

/// Checks `key` with the service (through the catalog `catalog_for` builds
/// over it), then stores it only if it is accepted. Blocking. Failures are
/// codes: `api_key_missing` or `api_key_rejected` for a blank or malformed
/// key, then whatever the service answers (`api_key_rejected`, `network`,
/// `quota_exceeded`…); a refused key is wiped and never stored. Returns
/// only once the credential store has taken the key: if it refuses
/// (`secret_store_unavailable`…), its code comes back and a key stored
/// before stays in place.
pub fn verify_and_store_api_key<C, F>(
    shell: &Shell,
    key: String,
    catalog_for: F,
) -> Result<(), ShellError>
where
    C: VoiceCatalog,
    F: FnOnce(Arc<dyn SecretStore>) -> C,
{
    let key = ApiKey::parse(key)?;
    let accepted = key_check::verify(key, catalog_for)?;
    let (reply, answer) = Reply::channel();
    shell.send(EngineCommand::SetApiKeyConfirmed {
        key: accepted,
        reply,
    })?;
    // The reply is dropped unanswered only when the engine stopped.
    answer.recv().map_err(|_| ShellError::EngineStopped)??;
    Ok(())
}

/// Deletes the stored key.
pub fn clear_api_key(shell: &Shell) -> Result<(), ShellError> {
    shell.send(EngineCommand::ClearApiKey)
}

/// Whether a key is stored.
pub fn has_api_key(shell: &Shell) -> bool {
    shell.engine().snapshot().api_key_present
}

/// Tauri wrappers.
pub mod ipc {
    use anyvox_core::error::ErrorCode;
    use anyvox_gemini::GeminiVoiceCatalog;
    use tauri::State;

    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_api_key(shell: State<'_, Shell>, key: String) -> Result<(), ShellError> {
        super::set_api_key(&shell, key)
    }

    /// Runs on a blocking thread: the check waits for the service.
    #[tauri::command]
    pub async fn verify_and_store_api_key(
        shell: State<'_, Shell>,
        key: String,
    ) -> Result<(), ShellError> {
        let shell = shell.inner().clone();
        tauri::async_runtime::spawn_blocking(move || {
            super::verify_and_store_api_key(&shell, key, GeminiVoiceCatalog::new)
        })
        .await
        // The thread panicked: nothing the user can act on.
        .map_err(|_| ShellError::Engine(ErrorCode::Internal))?
    }

    #[tauri::command]
    pub fn clear_api_key(shell: State<'_, Shell>) -> Result<(), ShellError> {
        super::clear_api_key(&shell)
    }

    #[tauri::command]
    pub fn has_api_key(shell: State<'_, Shell>) -> bool {
        super::has_api_key(&shell)
    }
}
