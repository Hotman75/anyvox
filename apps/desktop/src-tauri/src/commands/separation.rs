//! What the options about the people heard need: where the download of each
//! stands, start, give up.

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::dto::separation_setup::SeparationSetupDto;
    use crate::error::ShellError;
    use crate::separation_setup::{VoiceOption, VoiceSetups};

    #[tauri::command]
    pub fn separation_setup_status(
        setups: State<'_, VoiceSetups>,
        option: VoiceOption,
    ) -> SeparationSetupDto {
        SeparationSetupDto::new(option, &setups.of(option).status())
    }

    /// Downloads the files of `option`, then turns it on. Answers at once.
    #[tauri::command]
    pub fn install_separation(
        setups: State<'_, VoiceSetups>,
        option: VoiceOption,
    ) -> Result<(), ShellError> {
        Ok(setups.install(option)?)
    }

    #[tauri::command]
    pub fn cancel_separation_install(setups: State<'_, VoiceSetups>, option: VoiceOption) {
        setups.of(option).cancel();
    }
}
