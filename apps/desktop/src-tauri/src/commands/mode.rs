//! Mode of the engine: the call, or "try my voice".

use anyvox_core::api::command::EngineCommand;

use crate::dto::mode::ModeDto;
use crate::error::ShellError;
use crate::shell::Shell;

/// Switches mode, stopping the current one.
pub fn set_mode(shell: &Shell, mode: ModeDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetMode(mode.into()))
}

/// Settings window closed: "try my voice" lives in it, so the engine goes
/// back to the call mode (nothing happens if it is already there).
pub fn settings_closed(shell: &Shell) -> Result<(), ShellError> {
    set_mode(shell, ModeDto::Call)
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::dto::mode::ModeDto;
    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_mode(shell: State<'_, Shell>, mode: ModeDto) -> Result<(), ShellError> {
        super::set_mode(&shell, mode)
    }
}
