//! Snapshot and translation switches.

use anyvox_core::api::command::EngineCommand;

use crate::dto::snapshot::SnapshotDto;
use crate::dto::state::DirectionDto;
use crate::error::ShellError;
use crate::shell::Shell;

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

/// Includes or excludes one direction from the global switch.
pub fn set_direction_enabled(
    shell: &Shell,
    direction: DirectionDto,
    enabled: bool,
) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetDirectionEnabled {
        direction: direction.into(),
        enabled,
    })
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::dto::snapshot::SnapshotDto;
    use crate::dto::state::DirectionDto;
    use crate::error::ShellError;
    use crate::shell::Shell;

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
    pub fn set_direction_enabled(
        shell: State<'_, Shell>,
        direction: DirectionDto,
        enabled: bool,
    ) -> Result<(), ShellError> {
        super::set_direction_enabled(&shell, direction, enabled)
    }
}
