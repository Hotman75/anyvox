//! Prebuilt voices: the list, the choice of the one the other side
//! hears and of the one the user hears, and the preview.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};

use crate::dto::input;
use crate::dto::request::RequestDto;
use crate::dto::settings::VoiceDto;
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

/// Changes the voice of the user's own translated speech. Blocking: a
/// prebuilt voice must be in the list (`voice_unknown` otherwise), since a
/// session would not refuse it. Does nothing, without error, when a later
/// request already changed the voice.
pub fn set_voice(
    shell: &Shell,
    voices: &Voices,
    request: RequestDto,
    voice: VoiceDto,
) -> Result<(), ShellError> {
    set_voice_of(shell, voices, request, Direction::Outbound, voice)
}

/// As [`set_voice`] for `direction`'s voice: outbound the one the other
/// side hears, inbound the one the user hears. Each direction has its own
/// order of requests.
pub fn set_voice_of(
    shell: &Shell,
    voices: &Voices,
    request: RequestDto,
    direction: Direction,
    voice: VoiceDto,
) -> Result<(), ShellError> {
    let voice = input::voice(voice)?;
    if let VoiceChoice::Prebuilt(name) = &voice {
        voices.list().require(shell, name)?;
    }
    let command = match direction {
        Direction::Outbound => EngineCommand::SetVoice(voice),
        Direction::Inbound => EngineCommand::SetInboundVoice(voice),
    };
    let send = || shell.send(command);
    voices
        .choices_of(direction)
        .run(request, send)
        .unwrap_or(Ok(()))
}

/// Plays `voice` to the headphones during `ticket`'s turn; `on_start` is
/// called as the sound starts. Blocking: returns when it is over or
/// stopped.
pub fn play_voice_preview(
    shell: &Shell,
    voices: &Voices,
    ticket: Ticket,
    voice: String,
    on_start: &dyn Fn(),
) -> Result<(), ShellError> {
    play_voice_preview_of(shell, voices, ticket, Direction::Outbound, voice, on_start)
}

/// As [`play_voice_preview`], in the language `direction` translates into.
pub fn play_voice_preview_of(
    shell: &Shell,
    voices: &Voices,
    ticket: Ticket,
    direction: Direction,
    voice: String,
    on_start: &dyn Fn(),
) -> Result<(), ShellError> {
    let voice = VoiceName::new(voice).ok_or(ShellError::InvalidArgument)?;
    voices.play_preview_of(shell, ticket, direction, &voice, on_start)
}

/// Tauri wrappers. Those that wait for the service run on a blocking thread,
/// in any order: `request` tells which one the user asked for last.
pub mod ipc {
    use anyvox_core::config::direction::Direction;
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

    /// Direction a voice command is about; absent: the voice the other side
    /// hears.
    fn direction_or_outbound(direction: Option<DirectionDto>) -> Direction {
        direction.map_or(Direction::Outbound, Into::into)
    }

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
        voice: VoiceDto,
        direction: Option<DirectionDto>,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        let direction = direction_or_outbound(direction);
        blocking(move || super::set_voice_of(&shell, &voices, request, direction, voice)).await
    }

    #[tauri::command]
    pub async fn play_voice_preview(
        shell: State<'_, Shell>,
        voices: State<'_, Voices>,
        request: RequestDto,
        voice: String,
        on_start: Channel<()>,
        direction: Option<DirectionDto>,
    ) -> Result<(), ShellError> {
        let (shell, voices) = (shell.inner().clone(), voices.inner().clone());
        let direction = direction_or_outbound(direction);
        let ticket = voices.begin_preview(request);
        blocking(move || {
            // A page that is gone needs no news.
            let on_start = || drop(on_start.send(()));
            super::play_voice_preview_of(&shell, &voices, ticket, direction, voice, &on_start)
        })
        .await
    }

    #[tauri::command]
    pub fn stop_voice_preview(voices: State<'_, Voices>, request: RequestDto) {
        voices.stop_preview_asked(request);
    }
}
