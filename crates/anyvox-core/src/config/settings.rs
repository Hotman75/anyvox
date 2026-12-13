//! Persisted, versioned user settings. The API key is never part of them.

use crate::config::currency::CurrencyCode;
use crate::config::key_slot::KeySlot;
use crate::config::languages::{LanguageCode, LanguagePair};
use crate::config::listen_volume::DEFAULT_LISTEN_VOLUME;
use crate::config::theme::Theme;
use crate::config::voices::VoiceChoice;
use crate::config::volume::Volume;
use crate::metrics::cost::UsdMicros;
use crate::ports::app_audio::AppId;
use crate::ports::devices::DeviceId;

/// User settings, as saved by a [`SettingsStore`](crate::ports::settings_store::SettingsStore).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Schema version, for migrations.
    pub version: u32,
    /// Selected languages, unset until the user chooses.
    pub languages: Option<LanguagePair>,
    /// Voice of the translated speech.
    pub voice: VoiceChoice,
    /// Whether the outbound direction takes part in the global toggle.
    pub outbound_enabled: bool,
    /// Whether the inbound direction takes part in the global toggle.
    pub inbound_enabled: bool,
    /// Microphone; `None` follows the system default.
    pub microphone: Option<DeviceId>,
    /// Headphones for inbound translation; `None` follows the system default.
    pub headphones: Option<DeviceId>,
    /// Call application captured for the inbound direction.
    pub call_app: Option<AppId>,
    /// Optional monthly spending cap; `None` disables it.
    pub monthly_cap: Option<UsdMicros>,
    /// Currency costs are shown in; `None` follows the Windows region.
    pub currency: Option<CurrencyCode>,
    /// Interface language; `None` follows the Windows display language.
    pub ui_language: Option<LanguageCode>,
    /// Languages chosen recently, most recent first, listed first in menus.
    pub recent_languages: Vec<LanguageCode>,
    /// Whether the floating pill is shown while translating.
    pub pill_visible: bool,
    /// Speaker mode: the microphone is closed to the session while the
    /// translation plays.
    pub speaker_mode: bool,
    /// Volume of the translation played to the user.
    pub translation_volume: Volume,
    /// Whether the user hears their own translation in the headphones.
    pub hear_own_translation: bool,
    /// Colour theme of the windows.
    pub theme: Theme,
    /// Whether the first-use walkthrough was finished (or skipped). Set
    /// back to `false` to show it again.
    pub onboarding_done: bool,
    /// Whether the user accepted to tell the people in a call that their
    /// voice is translated, and to translate only with their agreement.
    pub consent_accepted: bool,
    /// API key the next connection uses.
    pub active_key: KeySlot,
    /// Application translated in the "listen" mode.
    pub listen_app: Option<AppId>,
    /// Level the listened application's sound is lowered to while the
    /// translation plays, relative to its own level (floored, see
    /// [`listen_depth`](crate::config::listen_volume::listen_depth)).
    pub listen_volume: Volume,
}

impl Settings {
    /// Current schema version.
    pub const CURRENT_VERSION: u32 = 1;
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: Self::CURRENT_VERSION,
            languages: None,
            voice: VoiceChoice::default(),
            outbound_enabled: true,
            inbound_enabled: true,
            microphone: None,
            headphones: None,
            call_app: None,
            monthly_cap: None,
            currency: None,
            ui_language: None,
            recent_languages: Vec::new(),
            pill_visible: true,
            speaker_mode: false,
            translation_volume: Volume::default(),
            hear_own_translation: false,
            theme: Theme::System,
            onboarding_done: false,
            consent_accepted: false,
            active_key: KeySlot::Free,
            listen_app: None,
            listen_volume: DEFAULT_LISTEN_VOLUME,
        }
    }
}
