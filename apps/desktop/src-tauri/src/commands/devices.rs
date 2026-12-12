//! Device and application selection. `None` follows the system default
//! (or, for the call application, captures none).

use anyvox_core::api::command::EngineCommand;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::devices::DeviceId;

use crate::error::ShellError;
use crate::shell::Shell;

/// Refuses an empty identifier.
fn identifier(id: Option<String>) -> Result<Option<String>, ShellError> {
    match id {
        Some(id) if id.trim().is_empty() => Err(ShellError::InvalidArgument),
        id => Ok(id),
    }
}

/// Selects the microphone.
pub fn select_microphone(shell: &Shell, id: Option<String>) -> Result<(), ShellError> {
    let id = identifier(id)?.map(DeviceId::new);
    shell.send(EngineCommand::SelectMicrophone(id))
}

/// Selects the headphones.
pub fn select_headphones(shell: &Shell, id: Option<String>) -> Result<(), ShellError> {
    let id = identifier(id)?.map(DeviceId::new);
    shell.send(EngineCommand::SelectHeadphones(id))
}

/// Selects the call application captured for the inbound direction.
pub fn select_call_app(shell: &Shell, id: Option<String>) -> Result<(), ShellError> {
    let id = identifier(id)?.map(AppId::new);
    shell.send(EngineCommand::SelectCallApp(id))
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn select_microphone(
        shell: State<'_, Shell>,
        id: Option<String>,
    ) -> Result<(), ShellError> {
        super::select_microphone(&shell, id)
    }

    #[tauri::command]
    pub fn select_headphones(
        shell: State<'_, Shell>,
        id: Option<String>,
    ) -> Result<(), ShellError> {
        super::select_headphones(&shell, id)
    }

    #[tauri::command]
    pub fn select_call_app(shell: State<'_, Shell>, id: Option<String>) -> Result<(), ShellError> {
        super::select_call_app(&shell, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_identifiers_are_refused() {
        assert_eq!(
            identifier(Some(" ".to_owned())),
            Err(ShellError::InvalidArgument)
        );
        assert_eq!(identifier(None), Ok(None));
    }
}
