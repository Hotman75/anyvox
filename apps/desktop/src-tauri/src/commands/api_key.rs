//! API key: goes from the interface to the credential store, never back.
//! The interface only learns whether a key is stored.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::ports::secrets::ApiKey;

use crate::error::ShellError;
use crate::shell::Shell;

/// Stores `key` in the credential store (through the engine). A blank key
/// fails with `api_key_missing`, one that is not printable ASCII with
/// `api_key_rejected`; the text is wiped either way. Whether the store
/// succeeded arrives as an event (`apiKeyPresenceChanged` or `error`).
pub fn set_api_key(shell: &Shell, key: String) -> Result<(), ShellError> {
    let key = ApiKey::parse(key)?;
    shell.send(EngineCommand::SetApiKey(key))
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
    use tauri::State;

    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_api_key(shell: State<'_, Shell>, key: String) -> Result<(), ShellError> {
        super::set_api_key(&shell, key)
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
