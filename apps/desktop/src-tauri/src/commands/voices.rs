//! Prebuilt voices: the list, the choice of each direction and the preview.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};

use crate::dto::input;
use crate::dto::request::RequestDto;
use crate::dto::settings::VoiceDto;
use crate::dto::state::DirectionDto;
use crate::dto::voice_info::VoiceInfoDto;
use crate::error::ShellError;
use crate::shell::Shell;
use crate::voices::Voices;
use crate::voices::turns::Ticket;

/// Every prebuilt voice the key in use gives access to. Blocking.
pub fn voice_list(shell: &Shell, voices: &Voices) -> Result<Vec<VoiceInfoDto>, ShellError> {
    let list = voices.list().load(shell)?;
    Ok(list.iter().map(VoiceInfoDto::from).collect())
}

/// Changes the voice of a direction's translated speech. Blocking: a
/// prebuilt voice must be in the list (`voice_unknown` otherwise), since a
/// session would not refuse it. Does nothing, without error, when a later
/// request already changed the voice of that direction.
pub fn set_voice(
    shell: &Shell,
    voices: &Voices,
    request: RequestDto,
    direction: DirectionDto,
    voice: VoiceDto,
) -> Result<(), ShellError> {
    let voice = checked(shell, voices, voice)?;
    let direction = direction.into();
    let send = || shell.send(EngineCommand::SetVoice { direction, voice });
    let sent = voices.choices(direction).run(request, send);
    sent.unwrap_or(Ok(()))
}

/// Changes the voice of the second person when two are told apart, in the
/// same way as [`set_voice`]. Blocking.
pub fn set_second_voice(
    shell: &Shell,
    voices: &Voices,
    request: RequestDto,
    voice: VoiceDto,
) -> Result<(), ShellError> {
    let voice = checked(shell, voices, voice)?;
    let send = || shell.send(EngineCommand::SetSecondVoice(voice));
    let sent = voices.second_choices().run(request, send);
    sent.unwrap_or(Ok(()))
}

/// Changes the voice of `person` (from 0) when each has their own, in the
/// same way as [`set_voice`]; `None`: the suggested one. Blocking.
pub fn set_person_voice(
    shell: &Shell,
    voices: &Voices,
    request: RequestDto,
    person: usize,
    voice: Option<VoiceDto>,
) -> Result<(), ShellError> {
    let order = voices
        .person_choices(person)
        .ok_or(ShellError::InvalidArgument)?;
    let voice = voice
        .map(|voice| checked(shell, voices, voice))
        .transpose()?;
    let send = || shell.send(EngineCommand::SetPersonVoice { person, voice });
    order.run(request, send).unwrap_or(Ok(()))
}

/// The voice asked for, in the list if it is a prebuilt one. Blocking.
fn checked(shell: &Shell, voices: &Voices, voice: VoiceDto) -> Result<VoiceChoice, ShellError> {
    let voice = input::voice(voice)?;
    if let VoiceChoice::Prebuilt(name) = &voice {
        voices.list().require(shell, name)?;
    }
    Ok(voice)
}

/// Plays `voice` to the headphones during `ticket`'s turn; `on_start` is
/// called as the sound starts. Blocking: returns when it is over or
/// stopped.
pub fn play_voice_preview(
    shell: &Shell,
    voices: &Voices,
    ticket: Ticket,
    direction: DirectionDto,
    voice: String,
    on_start: &dyn Fn(),
) -> Result<(), ShellError> {
    let voice = VoiceName::new(voice).ok_or(ShellError::InvalidArgument)?;
    voices.play_preview(shell, ticket, direction.into(), &voice, on_start)
}

/// Tauri wrappers. Those that wait for the service run on a blocking thread,
/// in any order: `request` tells which one the user asked for last.
pub mod ipc {
    use anyvox_core::error::ErrorCode;
    use tauri::State;
    use tauri::ipc::Channel;

    use crate::dto::request::RequestDto;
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
        request: RequestDto,
        direction: DirectionDto,
        voice: VoiceDto,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        blocking(move || super::set_voice(&shell, &voices, request, direction, voice)).await
    }

    #[tauri::command]
    pub async fn set_second_voice(
        shell: State<'_, Shell>,
        voices: State<'_, Voices>,
        request: RequestDto,
        voice: VoiceDto,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        blocking(move || super::set_second_voice(&shell, &voices, request, voice)).await
    }

    #[tauri::command]
    pub async fn set_person_voice(
        shell: State<'_, Shell>,
        voices: State<'_, Voices>,
        request: RequestDto,
        person: usize,
        voice: Option<VoiceDto>,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        blocking(move || super::set_person_voice(&shell, &voices, request, person, voice)).await
    }

    #[tauri::command]
    pub async fn play_voice_preview(
        shell: State<'_, Shell>,
        voices: State<'_, Voices>,
        request: RequestDto,
        direction: DirectionDto,
        voice: String,
        on_start: Channel<()>,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        let ticket = voices.begin_preview(request);
        blocking(move || {
            // A page that is gone needs no news.
            let on_start = || drop(on_start.send(()));
            super::play_voice_preview(&shell, &voices, ticket, direction, voice, &on_start)
        })
        .await
    }

    #[tauri::command]
    pub fn stop_voice_preview(voices: State<'_, Voices>, request: RequestDto) {
        voices.stop_preview_asked(request);
    }
}
