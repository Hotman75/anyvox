//! On-screen text: how the others are received, the text panel, and the
//! lines so far.

use anyvox_core::api::command::EngineCommand;

use crate::dto::received_as::ReceivedAsDto;
use crate::error::ShellError;
use crate::shell::Shell;

/// Chooses how the user receives the others: voice, text or both.
pub fn set_received_as(shell: &Shell, received: ReceivedAsDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetReceivedAs(received.into()))
}

/// Shows or hides the text panel of the main window.
pub fn set_text_panel_open(shell: &Shell, open: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetTextPanelOpen(open))
}

/// The Tauri commands, called by the interface.
pub mod ipc {
    use std::sync::Arc;

    use tauri::State;

    use crate::bridge::text_log::TextLog;
    use crate::dto::received_as::ReceivedAsDto;
    use crate::dto::text_line::TextLineDto;
    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_received_as(
        shell: State<'_, Shell>,
        received: ReceivedAsDto,
    ) -> Result<(), ShellError> {
        super::set_received_as(&shell, received)
    }

    #[tauri::command]
    pub fn set_text_panel_open(shell: State<'_, Shell>, open: bool) -> Result<(), ShellError> {
        super::set_text_panel_open(&shell, open)
    }

    /// The lines of the current translation, for a window just opened.
    #[tauri::command]
    pub fn text_lines(log: State<'_, Arc<TextLog>>) -> Vec<TextLineDto> {
        log.lines()
    }
}
