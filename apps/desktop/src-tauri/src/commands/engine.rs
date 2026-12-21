//! Snapshot, translation switches and pause.

use anyvox_core::api::command::EngineCommand;

use crate::dto::call_scope::CallScopeDto;
use crate::dto::snapshot::SnapshotDto;
use crate::error::ShellError;
use crate::shell::Shell;
use crate::start_refusals::StartRefusals;

/// The engine's latest snapshot.
pub fn get_snapshot(shell: &Shell) -> SnapshotDto {
    shell.engine().snapshot().into()
}

/// Switches translation on or off.
pub fn set_translation_enabled(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetTranslationEnabled(enabled))
}

/// Flips the global translation switch.
pub fn toggle_translation(shell: &Shell) -> Result<(), ShellError> {
    shell.send(EngineCommand::ToggleTranslation)
}

/// Pauses translation (`true`) or resumes it: its sessions stay open,
/// nothing is sent meanwhile. Ignored while translation is off.
pub fn set_translation_paused(shell: &Shell, paused: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetTranslationPaused(paused))
}

/// Pauses translation, or resumes it when paused.
pub fn toggle_translation_paused(shell: &Shell) -> Result<(), ShellError> {
    shell.send(EngineCommand::ToggleTranslationPaused)
}

/// Why a start asked outside the windows was refused, for the main window
/// that opens to tell it; given once.
pub fn take_start_refusal(refusals: &StartRefusals) -> Option<&'static str> {
    refusals.take()
}

/// Chooses which voices a call translates; applies while translating.
pub fn set_call_scope(shell: &Shell, scope: CallScopeDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetCallScope(scope.into()))
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::dto::call_scope::CallScopeDto;
    use crate::dto::snapshot::SnapshotDto;
    use crate::error::ShellError;
    use crate::shell::Shell;
    use crate::start_refusals::StartRefusals;

    #[tauri::command]
    pub fn get_snapshot(shell: State<'_, Shell>) -> SnapshotDto {
        super::get_snapshot(&shell)
    }

    #[tauri::command]
    pub fn set_translation_enabled(
        shell: State<'_, Shell>,
        enabled: bool,
    ) -> Result<(), ShellError> {
        super::set_translation_enabled(&shell, enabled)
    }

    #[tauri::command]
    pub fn toggle_translation(shell: State<'_, Shell>) -> Result<(), ShellError> {
        super::toggle_translation(&shell)
    }

    #[tauri::command]
    pub fn set_translation_paused(shell: State<'_, Shell>, paused: bool) -> Result<(), ShellError> {
        super::set_translation_paused(&shell, paused)
    }

    #[tauri::command]
    pub fn toggle_translation_paused(shell: State<'_, Shell>) -> Result<(), ShellError> {
        super::toggle_translation_paused(&shell)
    }

    #[tauri::command]
    pub fn take_start_refusal(refusals: State<'_, StartRefusals>) -> Option<&'static str> {
        super::take_start_refusal(&refusals)
    }

    #[tauri::command]
    pub fn set_call_scope(shell: State<'_, Shell>, scope: CallScopeDto) -> Result<(), ShellError> {
        super::set_call_scope(&shell, scope)
    }
}
