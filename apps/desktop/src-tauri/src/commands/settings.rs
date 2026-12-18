//! Settings changes. Values are checked before reaching the engine. The
//! voices, checked with the service, are in [`super::voices`]; the global
//! shortcut, registered with Windows, in [`super::shortcut`].

use anyvox_core::api::command::EngineCommand;
use anyvox_core::config::volume::Volume;
use anyvox_core::metrics::cost::UsdMicros;

use crate::dto::input;
use crate::dto::settings::{CloseActionDto, LanguagePairDto, ThemeDto};
use crate::dto::start_mode::StartModeDto;
use crate::error::ShellError;
use crate::onboarding_entry::OnboardingSession;
use crate::shell::Shell;

/// Changes the language pair.
pub fn set_languages(shell: &Shell, languages: LanguagePairDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetLanguages(input::languages(languages)?))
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

/// Replaces the favourite voices, in the user's order.
pub fn set_favorite_voices(shell: &Shell, names: Vec<String>) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetFavoriteVoices(input::favorite_voices(
        names,
    )?))
}

/// Chooses what closing the main window does.
pub fn set_close_action(shell: &Shell, action: CloseActionDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetCloseAction(action.into()))
}

/// Chooses the mode the application starts in.
pub fn set_start_mode(shell: &Shell, mode: StartModeDto) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetStartMode(mode.into()))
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

/// Tells apart two people speaking at once, or translates them together.
pub fn set_separate_voices(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetSeparateVoices(enabled))
}

/// Gives each person heard a voice of their own, or the same to all.
pub fn set_voice_per_person(shell: &Shell, enabled: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetVoicePerPerson(enabled))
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
pub fn set_onboarding_done(
    shell: &Shell,
    session: &OnboardingSession,
    done: bool,
) -> Result<(), ShellError> {
    // First: the main window reads it as soon as the engine answers.
    session.marked(done);
    shell.send(EngineCommand::SetOnboardingDone(done))
}

/// Records whether the user accepted the consent notice.
pub fn set_consent_accepted(shell: &Shell, accepted: bool) -> Result<(), ShellError> {
    shell.send(EngineCommand::SetConsentAccepted(accepted))
}

/// Tauri wrappers.
pub mod ipc {
    use tauri::State;

    use crate::dto::settings::{CloseActionDto, LanguagePairDto, ThemeDto};
    use crate::dto::start_mode::StartModeDto;
    use crate::error::ShellError;
    use crate::onboarding_entry::OnboardingSession;
    use crate::separation_setup::{VoiceOption, VoiceSetups};
    use crate::shell::Shell;

    #[tauri::command]
    pub fn set_languages(
        shell: State<'_, Shell>,
        languages: LanguagePairDto,
    ) -> Result<(), ShellError> {
        super::set_languages(&shell, languages)
    }

    #[tauri::command]
    pub fn set_start_mode(shell: State<'_, Shell>, mode: StartModeDto) -> Result<(), ShellError> {
        super::set_start_mode(&shell, mode)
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
    pub fn set_favorite_voices(
        shell: State<'_, Shell>,
        names: Vec<String>,
    ) -> Result<(), ShellError> {
        super::set_favorite_voices(&shell, names)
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
    pub fn set_separate_voices(
        shell: State<'_, Shell>,
        setups: State<'_, VoiceSetups>,
        enabled: bool,
    ) -> Result<(), ShellError> {
        if enabled {
            setups.of(VoiceOption::VoicePerPerson).leave_off();
        }
        super::set_separate_voices(&shell, enabled)
    }

    #[tauri::command]
    pub fn set_voice_per_person(
        shell: State<'_, Shell>,
        setups: State<'_, VoiceSetups>,
        enabled: bool,
    ) -> Result<(), ShellError> {
        if enabled {
            setups.of(VoiceOption::SeparateVoices).leave_off();
        }
        super::set_voice_per_person(&shell, enabled)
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
    pub fn set_onboarding_done(
        shell: State<'_, Shell>,
        session: State<'_, OnboardingSession>,
        done: bool,
    ) -> Result<(), ShellError> {
        super::set_onboarding_done(&shell, &session, done)
    }

    #[tauri::command]
    pub fn set_consent_accepted(shell: State<'_, Shell>, accepted: bool) -> Result<(), ShellError> {
        super::set_consent_accepted(&shell, accepted)
    }
}
