//! Usage figures: closing the message about their reset.

use anyvox_core::api::command::EngineCommand;

use crate::error::ShellError;
use crate::shell::Shell;

/// Closes the message telling that the saved usage was reset.
pub fn dismiss_usage_reset(shell: &Shell) -> Result<(), ShellError> {
    shell.send(EngineCommand::DismissUsageReset)
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn dismiss_usage_reset(shell: State<'_, Shell>) -> Result<(), ShellError> {
        super::dismiss_usage_reset(&shell)
    }
}
