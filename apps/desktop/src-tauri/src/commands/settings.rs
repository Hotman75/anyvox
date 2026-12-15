//! Settings changes. Values are checked before reaching the engine.

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::volume::Volume;
use anyvox_core::metrics::cost::UsdMicros;

use crate::dto::input;
use crate::dto::settings::{CloseActionDto, LanguagePairDto, ThemeDto, VoiceDto};
use crate::dto::start_mode::StartModeDto;
use crate::dto::state::DirectionDto;
use crate::error::ShellError;
use crate::shell::Shell;

/// Changes the language pair.
pub fn set_languages(shell: &Shell, languages: LanguagePairDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetLanguages(input::languages(languages)?))
}

/// Changes the voice of a direction's translated speech.
pub fn set_voice(
    shell: &Shell,
    direction: DirectionDto,
    voice: VoiceDto,
) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetVoice {
        direction: direction.into(),
        voice: input::voice(voice)?,
    })
}

/// Sets (micro-dollars) or clears (`None`) the monthly spending cap.
pub fn set_monthly_cap(shell: &Shell, cap_usd_micros: Option<u64>) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetMonthlyCap(cap_usd_micros.map(UsdMicros)))
}

/// Sets the display currency; `None` follows the Windows region.
pub fn set_currency(shell: &Shell, currency: Option<String>) -> Result<(), ShellError> {
    let currency = currency.as_deref().map(input::currency).transpose()?;
    shell.send(EngineCommand::SetCurrency(currency))
}

/// Sets the interface language; `None` follows the Windows display language.
pub fn set_ui_language(shell: &Shell, language: Option<String>) -> Result<(), ShellError> {
    let language = language.map(input::language).transpose()?;
    shell.send(EngineCommand::SetUiLanguage(language))
}

/// Shows or hides the floating pill while translating.
pub fn set_pill_visible(shell: &Shell, visible: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetPillVisible(visible))
}

/// Replaces the favourite languages, in the user's order.
pub fn set_favorite_languages(shell: &Shell, codes: Vec<String>) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetFavoriteLanguages(
        input::favorite_languages(codes)?,
    ))
}

/// Chooses what closing the main window does.
pub fn set_close_action(shell: &Shell, action: CloseActionDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetCloseAction(action.into()))
}

/// Chooses the mode the application starts in.
pub fn set_start_mode(shell: &Shell, mode: StartModeDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetStartMode(mode.into()))
}

/// Changes the global shortcut that switches translation; `None`: no
/// shortcut.
pub fn set_toggle_shortcut(shell: &Shell, shortcut: Option<String>) -> Result<(), ShellError> {
    let shortcut = shortcut.as_deref().map(input::shortcut).transpose()?;
    shell.send(EngineCommand::SetToggleShortcut(shortcut))
}

/// Switches speaker mode on or off.
pub fn set_speaker_mode(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetSpeakerMode(enabled))
}

/// Sets the translation volume, in percent (0 to 100).
pub fn set_translation_volume(shell: &Shell, percent: u8) -> Result<(), ShellError> {
    if percent > Volume::MAX.percent() {
        return Err(ShellError::InvalidArgument);
    }
    shell.send(EngineCommand::SetTranslationVolume(Volume::from_percent(
        percent,
    )))
}

/// Lets the user hear their own translation, or not.
pub fn set_hear_own_translation(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetHearOwnTranslation(enabled))
}

/// Sets the colour theme of the windows.
pub fn set_theme(shell: &Shell, theme: ThemeDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetTheme(theme.into()))
}

/// Marks the first-use walkthrough as finished, or to be shown again.
pub fn set_onboarding_done(shell: &Shell, done: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetOnboardingDone(done))
}

/// Records whether the user accepted the consent notice.
pub fn set_consent_accepted(shell: &Shell, accepted: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetConsentAccepted(accepted))
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::dto::settings::{CloseActionDto, LanguagePairDto, ThemeDto, VoiceDto};
    use crate::dto::start_mode::StartModeDto;
    use crate::dto::state::DirectionDto;
    use crate::error::ShellError;
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_languages(
        shell: State<'_, Shell>,
        languages: LanguagePairDto,
    ) -> Result<(), ShellError> {
        super::set_languages(&shell, languages)
    }

    #[tauri::command]
    pub fn set_voice(
        shell: State<'_, Shell>,
        direction: DirectionDto,
        voice: VoiceDto,
    ) -> Result<(), ShellError> {
        super::set_voice(&shell, direction, voice)
    }

    #[tauri::command]
    pub fn set_start_mode(shell: State<'_, Shell>, mode: StartModeDto) -> Result<(), ShellError> {
        super::set_start_mode(&shell, mode)
    }

    #[tauri::command]
    pub fn set_toggle_shortcut(
        shell: State<'_, Shell>,
        shortcut: Option<String>,
    ) -> Result<(), ShellError> {
        super::set_toggle_shortcut(&shell, shortcut)
    }

    #[tauri::command]
    pub fn set_monthly_cap(
        shell: State<'_, Shell>,
        cap_usd_micros: Option<u64>,
    ) -> Result<(), ShellError> {
        super::set_monthly_cap(&shell, cap_usd_micros)
    }

    #[tauri::command]
    pub fn set_currency(
        shell: State<'_, Shell>,
        currency: Option<String>,
    ) -> Result<(), ShellError> {
        super::set_currency(&shell, currency)
    }

    #[tauri::command]
    pub fn set_ui_language(
        shell: State<'_, Shell>,
        language: Option<String>,
    ) -> Result<(), ShellError> {
        super::set_ui_language(&shell, language)
    }

    #[tauri::command]
    pub fn set_pill_visible(shell: State<'_, Shell>, visible: bool) -> Result<(), ShellError> {
        super::set_pill_visible(&shell, visible)
    }

    #[tauri::command]
    pub fn set_favorite_languages(
        shell: State<'_, Shell>,
        codes: Vec<String>,
    ) -> Result<(), ShellError> {
        super::set_favorite_languages(&shell, codes)
    }

    #[tauri::command]
    pub fn set_close_action(
        shell: State<'_, Shell>,
        action: CloseActionDto,
    ) -> Result<(), ShellError> {
        super::set_close_action(&shell, action)
    }

    #[tauri::command]
    pub fn set_speaker_mode(shell: State<'_, Shell>, enabled: bool) -> Result<(), ShellError> {
        super::set_speaker_mode(&shell, enabled)
    }

    #[tauri::command]
    pub fn set_translation_volume(shell: State<'_, Shell>, percent: u8) -> Result<(), ShellError> {
        super::set_translation_volume(&shell, percent)
    }

    #[tauri::command]
    pub fn set_hear_own_translation(
        shell: State<'_, Shell>,
        enabled: bool,
    ) -> Result<(), ShellError> {
        super::set_hear_own_translation(&shell, enabled)
    }

    #[tauri::command]
    pub fn set_theme(shell: State<'_, Shell>, theme: ThemeDto) -> Result<(), ShellError> {
        super::set_theme(&shell, theme)
    }

    #[tauri::command]
    pub fn set_onboarding_done(shell: State<'_, Shell>, done: bool) -> Result<(), ShellError> {
        super::set_onboarding_done(&shell, done)
    }

    #[tauri::command]
    pub fn set_consent_accepted(shell: State<'_, Shell>, accepted: bool) -> Result<(), ShellError> {
        super::set_consent_accepted(&shell, accepted)
    }
}
