//! Commands sent to the engine.

use crate::api::reply::Reply;
use crate::config::currency::CurrencyCode;
use crate::config::direction::Direction;
use crate::config::key_slot::KeySlot;
use crate::config::languages::{LanguageCode, LanguagePair};
use crate::config::mode::Mode;
use crate::config::theme::Theme;
use crate::config::voices::VoiceChoice;
use crate::config::volume::Volume;
use crate::error::ErrorCode;
use crate::metrics::cost::UsdMicros;
use crate::ports::app_audio::AppId;
use crate::ports::devices::DeviceId;
use crate::ports::secrets::ApiKey;

/// Request to the engine. The tray, the global shortcut and the window all
/// go through the same commands.
#[derive(Debug)]
#[non_exhaustive]
pub enum EngineCommand {
    /// Switches translation on or off for every enabled direction.
    SetTranslationEnabled(bool),
    /// Flips the global translation switch.
    ToggleTranslation,
    /// Includes or excludes one direction from the global switch.
    SetDirectionEnabled {
        /// Direction concerned.
        direction: Direction,
        /// Whether it takes part.
        enabled: bool,
    },
    /// Changes the language pair (applied without a gap through a new session).
    SetLanguages(LanguagePair),
    /// Changes the voice of the translated speech.
    SetVoice(VoiceChoice),
    /// Selects the microphone; `None` follows the system default.
    SelectMicrophone(Option<DeviceId>),
    /// Selects the headphones; `None` follows the system default.
    SelectHeadphones(Option<DeviceId>),
    /// Selects the call application captured for the inbound direction.
    SelectCallApp(Option<AppId>),
    /// Selects the application translated in the "listen" mode.
    SelectListenApp(Option<AppId>),
    /// Sets the level of the listened application while the translation
    /// plays (raised to 5 %).
    SetListenVolume(Volume),
    /// Sets or clears the monthly spending cap.
    SetMonthlyCap(Option<UsdMicros>),
    /// Sets the display currency; `None` follows the Windows region.
    SetCurrency(Option<CurrencyCode>),
    /// Sets the interface language; `None` follows the Windows display language.
    SetUiLanguage(Option<LanguageCode>),
    /// Shows or hides the floating pill while translating.
    SetPillVisible(bool),
    /// Switches speaker mode on or off.
    SetSpeakerMode(bool),
    /// Sets the volume of the translation played to the user.
    SetTranslationVolume(Volume),
    /// Lets the user hear their own translation in the headphones, or not.
    SetHearOwnTranslation(bool),
    /// Sets the colour theme of the windows.
    SetTheme(Theme),
    /// Marks the first-use walkthrough as finished, or to be shown again.
    SetOnboardingDone(bool),
    /// Records whether the user accepted the consent notice.
    SetConsentAccepted(bool),
    /// Stores an API key in `slot`. It never comes back out of the engine.
    /// When the slot in use holds no key, `slot` becomes the one in use.
    SetApiKey {
        /// Slot to store the key in.
        slot: KeySlot,
        /// Key to store.
        key: ApiKey,
    },
    /// Stores an API key in `slot` and answers on `reply` once the
    /// credential store has taken it (or refused it, with its code) and the
    /// snapshot showing it is published. A refusal is reported only there,
    /// not as an error event; a stored key stays as it was.
    SetApiKeyConfirmed {
        /// Slot to store the key in.
        slot: KeySlot,
        /// Key to store.
        key: ApiKey,
        /// Outcome of the write.
        reply: Reply<Result<(), ErrorCode>>,
    },
    /// Deletes the key of a slot. Deleting the key in use switches to the
    /// other slot when it holds a key.
    ClearApiKey(KeySlot),
    /// Uses the key of a slot from now on: sessions opened with the
    /// previous key (the warm one included) are closed. Answers on `reply`
    /// once the snapshot showing it is published; refused there (no error
    /// event) with [`ErrorCode::ApiKeyMissing`] when that slot holds no
    /// key, or [`ErrorCode::KeySwitchBusy`] while a translation or a "try
    /// my voice" trial runs.
    SelectApiKey {
        /// Slot to use.
        slot: KeySlot,
        /// Outcome of the switch.
        reply: Reply<Result<(), ErrorCode>>,
    },
    /// Starts or stops level events (only while a window listens).
    SetLevelsSubscribed(bool),
    /// Switches to another mode, stopping the current one (leaving the
    /// call mode switches translation off). Not saved.
    SetMode(Mode),
    /// Stops every stream and session before the application exits.
    Shutdown,
}
