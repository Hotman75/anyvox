//! Persisted, versioned user settings. The API key is never part of them.

use crate::config::call_scope::CallScope;
use crate::config::close_action::CloseAction;
use crate::config::currency::CurrencyCode;
use crate::config::direction::Direction;
use crate::config::key_slot::KeySlot;
use crate::config::languages::{LanguageCode, LanguagePair};
use crate::config::original_volume::DEFAULT_ORIGINAL_VOLUME;
use crate::config::shortcut::Shortcut;
use crate::config::speak::{SpeakOutput, SpeakPlayback};
use crate::config::start_mode::StartMode;
use crate::config::theme::Theme;
use crate::config::voices::{VoiceChoice, VoiceName};
use crate::config::volume::Volume;
use crate::metrics::cost::UsdMicros;
use crate::people::MAX_PEOPLE;
use crate::ports::app_audio::AppId;
use crate::ports::devices::DeviceId;
use std::path::PathBuf;

/// User settings, as saved by a [`SettingsStore`](crate::ports::settings_store::SettingsStore).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Schema version, for migrations.
    pub version: u32,
    /// Selected languages, unset until the user chooses.
    pub languages: Option<LanguagePair>,
    /// Voice of the user's translation, the one the others hear.
    pub voice_outbound: VoiceChoice,
    /// Voice of the others' translation, the one the user hears.
    pub voice_inbound: VoiceChoice,
    /// Voice of the second person's translation when two people speak at
    /// once and [`Settings::separate_voices`] is on.
    pub voice_second: VoiceChoice,
    /// Whether two people speaking at once are told apart on this computer
    /// and each translated by its own session (about half a second later,
    /// and up to twice the cost). Off by default.
    pub separate_voices: bool,
    /// Whether each person heard (four at most) is recognised by their
    /// voice on this computer and translated with a voice of their own.
    /// Wins over [`Settings::separate_voices`]. Off by default.
    pub voice_per_person: bool,
    /// Voice of each person; `None` for the default one.
    pub people_voices: [Option<VoiceChoice>; MAX_PEOPLE],
    /// Directions translated in the call mode.
    pub call_scope: CallScope,
    /// Microphone; `None` follows the system default.
    pub microphone: Option<DeviceId>,
    /// Headphones for inbound translation; `None` follows the system default.
    pub headphones: Option<DeviceId>,
    /// Call application captured for the inbound direction.
    pub call_app: Option<AppId>,
    /// Daily spending threshold, which only warns; `None` disables it.
    pub daily_cap: Option<UsdMicros>,
    /// Monthly spending threshold, also the cap translation stops at (see
    /// [`Settings::stop_at_cap`]); `None` disables it.
    pub monthly_cap: Option<UsdMicros>,
    /// Whether translation stops once the month's threshold is reached.
    pub stop_at_cap: bool,
    /// Whether a Windows notification tells a spending threshold reached.
    pub notify_spending: bool,
    /// Whether the application looks for its own updates (at start, then
    /// once a day). Off: no request at all.
    pub check_updates: bool,
    /// Currency costs are shown in; `None` follows the Windows region.
    pub currency: Option<CurrencyCode>,
    /// Interface language; `None` follows the Windows display language.
    pub ui_language: Option<LanguageCode>,
    /// Languages chosen recently, most recent first, listed first in menus.
    pub recent_languages: Vec<LanguageCode>,
    /// The user's favourite languages, in their order, without repeats and
    /// at most [`MAX_FAVORITE_LANGUAGES`](crate::config::favorite_languages::MAX_FAVORITE_LANGUAGES).
    pub favorite_languages: Vec<LanguageCode>,
    /// The user's favourite voices, shared by both directions, in their
    /// order, without repeats and at most
    /// [`MAX_FAVORITE_VOICES`](crate::config::favorite_voices::MAX_FAVORITE_VOICES).
    pub favorite_voices: Vec<VoiceName>,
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
    /// Level the listened application's sound (or the call application's,
    /// in a call) is lowered to while the translation plays, relative to its
    /// own level (floored, see
    /// [`original_depth`](crate::config::original_volume::original_depth)).
    pub original_volume: Volume,
    /// Where the "speak" mode's translation goes.
    pub speak_output: SpeakOutput,
    /// How the "speak" mode's translation plays on a device.
    pub speak_playback: SpeakPlayback,
    /// "I listen with headphones" off: in the "speak" mode, the microphone
    /// is closed while the translation plays continuously on a device, so
    /// the loudspeakers are not translated again. On by default.
    pub speak_echo_guard: bool,
    /// Folder the last recording was saved to, offered first next time.
    /// Never logged nor reported.
    pub recording_folder: Option<PathBuf>,
    /// What closing the main window does.
    pub close_action: CloseAction,
    /// Mode the application starts in.
    pub start_mode: StartMode,
    /// Global shortcut switching translation; `None` for none.
    pub toggle_shortcut: Option<Shortcut>,
}

impl Settings {
    /// Current schema version.
    pub const CURRENT_VERSION: u32 = 1;

    /// Voice of the translation of `direction`.
    pub fn voice(&self, direction: Direction) -> &VoiceChoice {
        match direction {
            Direction::Outbound => &self.voice_outbound,
            Direction::Inbound => &self.voice_inbound,
        }
    }

    /// Chooses the voice of the translation of `direction`.
    pub fn set_voice(&mut self, direction: Direction, voice: VoiceChoice) {
        match direction {
            Direction::Outbound => self.voice_outbound = voice,
            Direction::Inbound => self.voice_inbound = voice,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: Self::CURRENT_VERSION,
            languages: None,
            voice_outbound: VoiceChoice::default(),
            voice_inbound: VoiceChoice::default(),
            voice_second: VoiceChoice::default(),
            separate_voices: false,
            voice_per_person: false,
            people_voices: [const { None }; MAX_PEOPLE],
            call_scope: CallScope::Both,
            microphone: None,
            headphones: None,
            call_app: None,
            daily_cap: None,
            monthly_cap: None,
            stop_at_cap: true,
            notify_spending: true,
            check_updates: true,
            currency: None,
            ui_language: None,
            recent_languages: Vec::new(),
            favorite_languages: Vec::new(),
            favorite_voices: Vec::new(),
            pill_visible: true,
            speaker_mode: false,
            translation_volume: Volume::default(),
            hear_own_translation: false,
            theme: Theme::System,
            onboarding_done: false,
            consent_accepted: false,
            active_key: KeySlot::Free,
            listen_app: None,
            original_volume: DEFAULT_ORIGINAL_VOLUME,
            speak_output: SpeakOutput::default(),
            speak_playback: SpeakPlayback::default(),
            speak_echo_guard: true,
            recording_folder: None,
            close_action: CloseAction::Tray,
            start_mode: StartMode::default(),
            toggle_shortcut: Some(Shortcut::default()),
        }
    }
}
