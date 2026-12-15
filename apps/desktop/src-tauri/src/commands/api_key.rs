//! API keys (free and paid slots): they go from the interface to the
//! credential store, never back. The interface only learns which slots hold
//! a key and which one is in use.

use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::reply::Reply;
use anyvox_core::ports::secrets::{ApiKey, SecretStore};
use anyvox_core::ports::voice_catalog::VoiceCatalog;

use crate::dto::api_keys::KeySlotDto;
use crate::error::ShellError;
use crate::key_check;
use crate::shell::Shell;

/// Stores `key` in `slot` of the credential store (through the engine),
/// without checking it with the service. A blank key fails with
/// `api_key_missing`, one that is not printable ASCII with
/// `api_key_rejected`; the text is wiped either way. Whether the store
/// succeeded arrives as an event (`apiKeyPresenceChanged` or `error`).
/// Not exposed to the interface (which goes through
/// [`verify_and_store_api_key`]); kept for the shell's tests.
pub fn set_api_key(shell: &Shell, slot: KeySlotDto, key: String) -> Result<(), ShellError> {
    let key = ApiKey::parse(key)?;
    let slot = slot.into();
    shell
        .key_generations()
        .change(slot, || shell.send(EngineCommand::SetApiKey { slot, key }))
}

/// Checks `key` with the service (through the catalog `catalog_for` builds
/// over it), then stores it in `slot` only if it is accepted. Blocking. Failures are
/// codes: `api_key_missing` or `api_key_rejected` for a blank or malformed
/// key, then whatever the service answers (`api_key_rejected`, `network`,
/// `quota_exceeded`…); a refused key is wiped and never stored. Returns
/// only once the credential store has taken the key: if it refuses
/// (`secret_store_unavailable`…), its code comes back and a key stored
/// before stays in place. If the slot was emptied or given another key
/// while this one was checked, it is not stored: `api_key_changed`.
pub fn verify_and_store_api_key<C, F>(
    shell: &Shell,
    slot: KeySlotDto,
    key: String,
    catalog_for: F,
) -> Result<(), ShellError>
where
    C: VoiceCatalog,
    F: FnOnce(Arc<dyn SecretStore>) -> C,
{
    let key = ApiKey::parse(key)?;
    let slot = slot.into();
    let seen = shell.key_generations().current(slot);
    let accepted = key_check::verify(key, catalog_for)?;
    let (reply, answer) = Reply::channel();
    shell
        .key_generations()
        .change_if_unchanged(slot, seen, || {
            shell.send(EngineCommand::SetApiKeyConfirmed {
                slot,
                key: accepted,
                reply,
            })
        })??;
    // The reply is dropped unanswered only when the engine stopped.
    answer.recv().map_err(|_| ShellError::EngineStopped)??;
    // What was asked of the service until now may have used the old key.
    shell.key_generations().confirm(slot);
    Ok(())
}

/// Deletes the key of `slot`. Deleting the key in use switches to the other
/// one when it is stored.
pub fn clear_api_key(shell: &Shell, slot: KeySlotDto) -> Result<(), ShellError> {
    let slot = slot.into();
    shell
        .key_generations()
        .change(slot, || shell.send(EngineCommand::ClearApiKey(slot)))
}

/// Uses the key of `slot` from now on (sessions on the previous key are
/// closed). Blocking: the engine thread decides and answers once its
/// snapshot shows the switch. Fails with `api_key_missing` when that slot
/// holds no key, `key_switch_busy` while a translation or a "try my voice"
/// trial runs.
pub fn select_api_key(shell: &Shell, slot: KeySlotDto) -> Result<(), ShellError> {
    let (reply, answer) = Reply::channel();
    shell.send(EngineCommand::SelectApiKey {
        slot: slot.into(),
        reply,
    })?;
    // The reply is dropped unanswered only when the engine stopped.
    answer.recv().map_err(|_| ShellError::EngineStopped)??;
    Ok(())
}

/// Whether the key in use is stored. Not exposed to the interface (the
/// snapshot says it); kept for the shell's tests.
pub fn has_api_key(shell: &Shell) -> bool {
    shell.engine().snapshot().api_key_present
}

/// Tauri wrappers.
pub mod ipc {
    use anyvox_core::error::ErrorCode;
    use anyvox_gemini::GeminiVoiceCatalog;
    use tauri::State;

    use crate::dto::api_keys::KeySlotDto;
    use crate::error::ShellError;
    use crate::shell::Shell;

    /// Runs on a blocking thread: the check waits for the service.
    #[tauri::command]
    pub async fn verify_and_store_api_key(
        shell: State<'_, Shell>,
        slot: KeySlotDto,
        key: String,
    ) -> Result<(), ShellError> {
        let shell = shell.inner().clone();
        tauri::async_runtime::spawn_blocking(move || {
            super::verify_and_store_api_key(&shell, slot, key, GeminiVoiceCatalog::new)
        })
        .await
        // The thread panicked: nothing the user can act on.
        .map_err(|_| ShellError::Engine(ErrorCode::Internal))?
    }

    #[tauri::command]
    pub fn clear_api_key(shell: State<'_, Shell>, slot: KeySlotDto) -> Result<(), ShellError> {
        super::clear_api_key(&shell, slot)
    }

    /// Runs on a blocking thread: it waits for the engine's answer.
    #[tauri::command]
    pub async fn select_api_key(
        shell: State<'_, Shell>,
        slot: KeySlotDto,
    ) -> Result<(), ShellError> {
        let shell = shell.inner().clone();
        tauri::async_runtime::spawn_blocking(move || super::select_api_key(&shell, slot))
            .await
            // The thread panicked: nothing the user can act on.
            .map_err(|_| ShellError::Engine(ErrorCode::Internal))?
    }
}
