//! Persisted, versioned user settings. The API key is never part of them.

use crate::config::bubble_style::BubbleStyle;
use crate::config::call_scope::CallScope;
use crate::config::close_action::CloseAction;
use crate::config::currency::CurrencyCode;
use crate::config::key_slot::KeySlot;
use crate::config::languages::{LanguageCode, LanguagePair};
use crate::config::original_volume::DEFAULT_ORIGINAL_VOLUME;
use crate::config::received_as::ReceivedAs;
use crate::config::shortcut::Shortcut;
use crate::config::speak::{SpeakOutput, SpeakPlayback};
use crate::config::start_mode::StartMode;
use crate::config::subtitles::SubtitleBand;
use crate::config::theme::Theme;
use crate::config::voices::{VoiceChoice, VoiceName};
use crate::config::volume::Volume;
use crate::metrics::cost::UsdMicros;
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
    /// Voice of the others' translation, the one the user hears: by
    /// default their own voice reproduced, else one of the service's.
    pub voice_inbound: VoiceChoice,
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
    /// How much the floating bubble shows.
    pub bubble_style: BubbleStyle,
    /// How the user receives the other person's translation.
    pub received_as: ReceivedAs,
    /// Whether the text panel is open beside the main window.
    pub text_panel_open: bool,
    /// The floating subtitle band.
    pub subtitles: SubtitleBand,
    /// Mode the application starts in.
    pub start_mode: StartMode,
    /// Global shortcut switching translation; `None` for none.
    pub toggle_shortcut: Option<Shortcut>,
    /// Global shortcut pausing and resuming translation; `None` for none.
    pub pause_shortcut: Option<Shortcut>,
    /// Global shortcut opening and closing the floating typed translation;
    /// `None` for none.
    pub typed_shortcut: Option<Shortcut>,
    /// Whether the floating typed translation stays above the other windows.
    pub typed_pinned: bool,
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
            voice_outbound: VoiceChoice::default(),
            voice_inbound: VoiceChoice::default(),
            call_scope: CallScope::default(),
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
            bubble_style: BubbleStyle::Full,
            received_as: ReceivedAs::Voice,
            text_panel_open: false,
            subtitles: SubtitleBand::default(),
            start_mode: StartMode::default(),
            toggle_shortcut: Some(Shortcut::default()),
            pause_shortcut: Some(Shortcut::default_pause()),
            typed_shortcut: Some(Shortcut::default_typed()),
            typed_pinned: true,
        }
    }
}
