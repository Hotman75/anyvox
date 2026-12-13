//! "Listen" mode: the application translated for the user and how low its
//! own sound goes while the translation plays.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::listen_volume::LISTEN_VOLUME_FLOOR;
use anyvox_core::config::volume::Volume;
use anyvox_core::ports::app_audio::AppId;

use crate::error::ShellError;
use crate::shell::Shell;

/// Selects the application to listen to; `None` listens to none.
pub fn select_listen_app(shell: &Shell, id: Option<String>) -> Result<(), ShellError> {
    let id = match id {
        Some(id) if id.trim().is_empty() => return Err(ShellError::InvalidArgument),
        id => id.map(AppId::new),
    };
    shell.send(EngineCommand::SelectListenApp(id))
}

/// Sets the "volume of the original", in percent of the application's own
/// level (5 to 100).
pub fn set_listen_volume(shell: &Shell, percent: u8) -> Result<(), ShellError> {
    if !(LISTEN_VOLUME_FLOOR..=Volume::MAX.percent()).contains(&percent) {
        return Err(ShellError::InvalidArgument);
    }
    shell.send(EngineCommand::SetListenVolume(Volume::from_percent(
        percent,
    )))
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn select_listen_app(
        shell: State<'_, Shell>,
        id: Option<String>,
    ) -> Result<(), ShellError> {
        super::select_listen_app(&shell, id)
    }

    #[tauri::command]
    pub fn set_listen_volume(shell: State<'_, Shell>, percent: u8) -> Result<(), ShellError> {
        super::set_listen_volume(&shell, percent)
    }
}
