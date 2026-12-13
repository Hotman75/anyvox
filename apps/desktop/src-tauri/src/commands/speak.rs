//! "Speak" mode settings: where its translation goes, how it plays, and
//! whether the microphone closes while it plays.

use anyvox_core::api::command::EngineCommand;

use crate::dto::speak::{SpeakOutputDto, SpeakPlaybackDto};
use crate::error::ShellError;
use crate::shell::Shell;

/// Chooses a playback device (`null` follows the Windows default) or a
/// file. Refused by the engine (`locked_while_live`, as an error event)
/// while the mode translates.
pub fn set_speak_output(shell: &Shell, output: SpeakOutputDto) -> Result<(), ShellError> {
    let output = output.into_core().ok_or(ShellError::InvalidArgument)?;
    shell.send(EngineCommand::SetSpeakOutput(output))
}

/// Plays continuously or sentence by sentence; refused like
/// [`set_speak_output`] while the mode translates.
pub fn set_speak_playback(shell: &Shell, playback: SpeakPlaybackDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetSpeakPlayback(playback.into()))
}

/// Closes the microphone while the translation plays on a device (`true`),
/// or not (the user listens with headphones). Applies at once.
pub fn set_speak_echo_guard(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetSpeakEchoGuard(enabled))
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::dto::speak::{SpeakOutputDto, SpeakPlaybackDto};
    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_speak_output(
        shell: State<'_, Shell>,
        output: SpeakOutputDto,
    ) -> Result<(), ShellError> {
        super::set_speak_output(&shell, output)
    }

    #[tauri::command]
    pub fn set_speak_playback(
        shell: State<'_, Shell>,
        playback: SpeakPlaybackDto,
    ) -> Result<(), ShellError> {
        super::set_speak_playback(&shell, playback)
    }

    #[tauri::command]
    pub fn set_speak_echo_guard(shell: State<'_, Shell>, enabled: bool) -> Result<(), ShellError> {
        super::set_speak_echo_guard(&shell, enabled)
    }
}
