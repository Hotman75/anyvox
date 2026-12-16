//! The virtual cable: where it stands, and VB-Audio's setup program. Both
//! wait for Windows, so they run on a blocking thread.

/// Tauri wrappers.
pub mod ipc {
    use std::sync::Arc;

    use anyvox_core::error::ErrorCode;
    use tauri::{Manager, State, WebviewWindow};

    use crate::cable_setup::CableSetup;
    use crate::dto::cable::{CablePresenceDto, CableSetupDto};
    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub async fn cable_setup_status(
        setup: State<'_, Arc<CableSetup>>,
    ) -> Result<CableSetupDto, ShellError> {
        let setup = Arc::clone(&setup);
        tauri::async_runtime::spawn_blocking(move || CableSetupDto::from(&*setup))
            .await
            // The thread panicked: nothing the user can act on.
            .map_err(|_| ShellError::Engine(ErrorCode::Internal))
    }

    /// Runs VB-Audio's setup program; Windows asks for the permission over
    /// the calling window. Answers once the program has ended.
    #[tauri::command]
    pub async fn install_cable(
        window: WebviewWindow,
        setup: State<'_, Arc<CableSetup>>,
    ) -> Result<CablePresenceDto, ShellError> {
        let setup = Arc::clone(&setup);
        let owner = window.hwnd().ok().map(|handle| handle.0 as isize);
        let presence = tauri::async_runtime::spawn_blocking(move || {
            let closing = || {
                window
                    .try_state::<Shell>()
                    .is_some_and(|shell| shell.is_installing())
            };
            setup.install(owner, closing)
        })
        .await
        // The thread panicked: nothing the user can act on.
        .map_err(|_| ShellError::Engine(ErrorCode::Internal))??;
        Ok(presence.into())
    }
}
