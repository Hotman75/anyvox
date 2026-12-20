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

/// Finishes the recording of "try my voice": its translation plays, then
/// the engine goes back to the call mode.
pub fn finish_try_voice(shell: &Shell) -> Result<(), ShellError> {
    shell.send(EngineCommand::FinishTryVoice)
}

/// `window` was closed: if its "try my voice" (settings section or first-use
/// walkthrough) is the one running, the engine goes back to the call mode;
/// otherwise nothing changes, so neither a call nor the "try my voice" of
/// another window is cut.
pub fn window_closed(shell: &Shell, window: &str) -> Result<(), ShellError> {
    end_try_voice_of(shell, window)
}

/// `window` stopped showing "try my voice" (the settings left its
/// section): as when it is closed, the engine goes back to the call mode
/// only if that window's "try my voice" is the one running. Merely visiting
/// the section and leaving it changes nothing, so a translation going on in
/// another mode is never cut.
pub fn try_voice_left(shell: &Shell, window: &str) -> Result<(), ShellError> {
    end_try_voice_of(shell, window)
}

/// Back to the call mode if `window` owns the running "try my voice".
fn end_try_voice_of(shell: &Shell, window: &str) -> Result<(), ShellError> {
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

    #[tauri::command]
    pub fn finish_try_voice(shell: State<'_, Shell>) -> Result<(), ShellError> {
        super::finish_try_voice(&shell)
    }

    /// The calling window left its "try my voice" without being closed.
    #[tauri::command]
    pub fn leave_try_voice(
        shell: State<'_, Shell>,
        window: WebviewWindow,
    ) -> Result<(), ShellError> {
        super::try_voice_left(&shell, window.label())
    }
}
