//! Prebuilt voices: the list, the choice of each direction and the preview.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};

use crate::dto::input;
use crate::dto::settings::VoiceDto;
use crate::dto::state::DirectionDto;
use crate::dto::voice_info::VoiceInfoDto;
use crate::error::ShellError;
use crate::shell::Shell;
use crate::voices::Voices;
use crate::voices::preview::Ticket;

/// Every prebuilt voice the key in use gives access to. Blocking.
pub fn voice_list(shell: &Shell, voices: &Voices) -> Result<Vec<VoiceInfoDto>, ShellError> {
    let list = voices.list().load(shell)?;
    Ok(list.iter().map(VoiceInfoDto::from).collect())
}

/// Changes the voice of a direction's translated speech. Blocking: a
/// prebuilt voice must be in the list (`voice_unknown` otherwise), since a
/// session would not refuse it.
pub fn set_voice(
    shell: &Shell,
    voices: &Voices,
    direction: DirectionDto,
    voice: VoiceDto,
) -> Result<(), ShellError> {
    let voice = input::voice(voice)?;
    if let VoiceChoice::Prebuilt(name) = &voice {
        voices.list().require(shell, name)?;
    }
    shell.send(EngineCommand::SetVoice {
        direction: direction.into(),
        voice,
    })
}

/// Plays `voice` to the headphones during `ticket`'s turn. Blocking:
/// returns when it is over or stopped.
pub fn play_voice_preview(
    shell: &Shell,
    voices: &Voices,
    ticket: Ticket,
    direction: DirectionDto,
    voice: String,
) -> Result<(), ShellError> {
    let voice = VoiceName::new(voice).ok_or(ShellError::InvalidArgument)?;
    voices.play_preview(shell, ticket, direction.into(), &voice)
}

/// Tauri wrappers. Those that wait for the service run on a blocking thread.
pub mod ipc {
    use anyvox_core::error::ErrorCode;
    use tauri::State;

    use crate::dto::settings::VoiceDto;
    use crate::dto::state::DirectionDto;
    use crate::dto::voice_info::VoiceInfoDto;
    use crate::error::ShellError;
    use crate::shell::Shell;
    use crate::voices::Voices;

    async fn blocking<T: Send + 'static>(
        work: impl FnOnce() -> Result<T, ShellError> + Send + 'static,
    ) -> Result<T, ShellError> {
        tauri::async_runtime::spawn_blocking(work)
            .await
            // The thread panicked: nothing the user can act on.
            .map_err(|_| ShellError::Engine(ErrorCode::Internal))?
    }

    #[tauri::command]
    pub async fn voice_list(
        shell: State<'_, Shell>,
        voices: State<'_, Voices>,
    ) -> Result<Vec<VoiceInfoDto>, ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        blocking(move || super::voice_list(&shell, &voices)).await
    }

    #[tauri::command]
    pub async fn set_voice(
        shell: State<'_, Shell>,
        voices: State<'_, Voices>,
        direction: DirectionDto,
        voice: VoiceDto,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        blocking(move || super::set_voice(&shell, &voices, direction, voice)).await
    }

    #[tauri::command]
    pub async fn play_voice_preview(
        shell: State<'_, Shell>,
        voices: State<'_, Voices>,
        direction: DirectionDto,
        voice: String,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        let ticket = voices.begin_preview();
        blocking(move || super::play_voice_preview(&shell, &voices, ticket, direction, voice)).await
    }

    #[tauri::command]
    pub fn stop_voice_preview(voices: State<'_, Voices>) {
        voices.stop_preview();
    }
}
