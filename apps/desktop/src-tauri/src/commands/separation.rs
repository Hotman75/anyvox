//! What giving each person heard a voice of their own needs: where its
//! download stands, start, give up.

/// Tauri wrappers.
pub mod ipc {
    use std::sync::Arc;

    use tauri::State;

    use crate::dto::separation_setup::SeparationSetupDto;
    use crate::error::ShellError;
    use crate::separation_setup::SeparationSetup;

    #[tauri::command]
    pub fn separation_setup_status(setup: State<'_, Arc<SeparationSetup>>) -> SeparationSetupDto {
        (&setup.status()).into()
    }

    /// Downloads the files, then turns the option on. Answers at once.
    #[tauri::command]
    pub fn install_separation(setup: State<'_, Arc<SeparationSetup>>) -> Result<(), ShellError> {
        Ok(setup.install()?)
    }

    #[tauri::command]
    pub fn cancel_separation_install(setup: State<'_, Arc<SeparationSetup>>) {
        setup.cancel();
    }
}
