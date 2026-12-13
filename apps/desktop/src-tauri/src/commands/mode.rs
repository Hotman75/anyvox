//! Mode of the engine: the call, or "try my voice".

use anyvox_core::api::command::EngineCommand;

use crate::dto::mode::ModeDto;
use crate::error::ShellError;
use crate::shell::Shell;

/// Switches mode, stopping the current one.
pub fn set_mode(shell: &Shell, mode: ModeDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetMode(mode.into()))
}

/// Switches mode at the request of `window` (its label), which then owns
/// "try my voice" until it asks for the call mode or is closed.
pub fn set_mode_from(shell: &Shell, window: &str, mode: ModeDto) -> Result<(), ShellError> {
    set_mode(shell, mode)?;
    shell.try_voice().asked(window, mode);
    Ok(())
}

/// `window` was closed: if its "try my voice" (settings section or first-use
/// walkthrough) is the one running, the engine goes back to the call mode;
/// otherwise nothing changes, so neither a call nor the "try my voice" of
/// another window is cut.
pub fn window_closed(shell: &Shell, window: &str) -> Result<(), ShellError> {
    if shell.try_voice().closed(window) {
        set_mode(shell, ModeDto::Call)
    } else {
        Ok(())
    }
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::{State, WebviewWindow};

    use crate::dto::mode::ModeDto;
    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_mode(
        shell: State<'_, Shell>,
        window: WebviewWindow,
        mode: ModeDto,
    ) -> Result<(), ShellError> {
        super::set_mode_from(&shell, window.label(), mode)
    }
}
