//! Updates of the application: the offer, the user's choice, the setting.

use std::sync::Arc;

use anyvox_core::api::command::EngineCommand;

use crate::dto::update::UpdateStatusDto;
use crate::error::ShellError;
use crate::shell::Shell;
use crate::updates::UpdateService;

/// The update offered, if any, and where it stands.
pub fn update_status(service: &UpdateService) -> UpdateStatusDto {
    UpdateStatusDto::from(&service.status())
}

/// Downloads and installs the update offered, then starts the application
/// again. Refused while translating or with a recording not saved.
pub fn install_update(service: &Arc<UpdateService>) -> Result<(), ShellError> {
    Ok(service.install()?)
}

/// Puts the offer off until the next start, or a newer version.
pub fn postpone_update(service: &UpdateService) {
    service.postpone();
}

/// Chooses whether updates are looked for.
pub fn set_check_updates(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetCheckUpdates(enabled))
}

/// Tauri wrappers.
pub mod ipc {
    use std::sync::Arc;

    use tauri::State;

    use crate::dto::update::UpdateStatusDto;
    use crate::error::ShellError;
    use crate::shell::Shell;
    use crate::updates::UpdateService;

    #[tauri::command]
    pub fn update_status(service: State<'_, Arc<UpdateService>>) -> UpdateStatusDto {
        super::update_status(&service)
    }

    #[tauri::command]
    pub fn install_update(service: State<'_, Arc<UpdateService>>) -> Result<(), ShellError> {
        super::install_update(&service)
    }

    #[tauri::command]
    pub fn postpone_update(service: State<'_, Arc<UpdateService>>) {
        super::postpone_update(&service);
    }

    #[tauri::command]
    pub fn set_check_updates(shell: State<'_, Shell>, enabled: bool) -> Result<(), ShellError> {
        super::set_check_updates(&shell, enabled)
    }
}
