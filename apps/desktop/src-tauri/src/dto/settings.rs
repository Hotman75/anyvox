//! User settings (never the API key).

use std::path::{Component, Path, Prefix};

use anyvox_core::config::close_action::CloseAction;
use anyvox_core::config::languages::LanguagePair;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::theme::Theme;
use anyvox_core::config::voices::VoiceChoice;
use serde::{Deserialize, Serialize};

use crate::dto::api_keys::KeySlotDto;
use crate::dto::bubble_style::BubbleStyleDto;
use crate::dto::call_scope::CallScopeDto;
use crate::dto::received_as::ReceivedAsDto;
use crate::dto::speak::{SpeakOutputDto, SpeakPlaybackDto};
use crate::dto::start_mode::StartModeDto;

/// "My language ⇄ the other person's language", as BCP-47 codes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguagePairDto {
    /// Language the user speaks and listens to.
    pub mine: String,
    /// Language of the other participants.
    pub theirs: String,
}

impl From<&LanguagePair> for LanguagePairDto {
    fn from(pair: &LanguagePair) -> Self {
        Self {
            mine: pair.mine.as_str().to_owned(),
            theirs: pair.theirs.as_str().to_owned(),
        }
    }
}

/// Voice of the translated speech.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum VoiceDto {
    /// Reproduce the speaker's timbre.
    Reproduced,
    /// A prebuilt voice listed by the service.
    Prebuilt {
        /// Voice name.
        name: String,
    },
}

impl From<&VoiceChoice> for VoiceDto {
    fn from(voice: &VoiceChoice) -> Self {
        match voice {
            VoiceChoice::Reproduced => Self::Reproduced,
            VoiceChoice::Prebuilt(name) => Self::Prebuilt {
                name: name.as_str().to_owned(),
            },
        }
    }
}

/// Colour theme of the windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeDto {
    /// Follows Windows.
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl From<Theme> for ThemeDto {
    fn from(theme: Theme) -> Self {
        match theme {
            Theme::System => Self::System,
            Theme::Light => Self::Light,
            Theme::Dark => Self::Dark,
        }
    }
}

impl From<ThemeDto> for Theme {
    fn from(theme: ThemeDto) -> Self {
        match theme {
            ThemeDto::System => Self::System,
            ThemeDto::Light => Self::Light,
            ThemeDto::Dark => Self::Dark,
        }
    }
}

/// What closing the main window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseActionDto {
    /// The application keeps running in the notification area.
    Tray,
    /// The application quits.
    Quit,
}

impl From<CloseAction> for CloseActionDto {
    fn from(action: CloseAction) -> Self {
        match action {
            CloseAction::Tray => Self::Tray,
            CloseAction::Quit => Self::Quit,
        }
    }
}

impl From<CloseActionDto> for CloseAction {
    fn from(action: CloseActionDto) -> Self {
        match action {
            CloseActionDto::Tray => Self::Tray,
            CloseActionDto::Quit => Self::Quit,
        }
    }
}

/// User settings, as the interface sees them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    /// Selected languages, unset until the user chooses.
    pub languages: Option<LanguagePairDto>,
    /// Voice the other side hears.
    pub voice_outbound: VoiceDto,
    /// Voice the user hears.
    pub voice_inbound: VoiceDto,
    /// Voices a call translates.
    pub call_scope: CallScopeDto,
    /// Microphone; `null` follows the system default.
    pub microphone: Option<String>,
    /// Headphones; `null` follows the system default.
    pub headphones: Option<String>,
    /// Call application captured for the inbound direction.
    pub call_app: Option<String>,
    /// Application translated in "listen" mode.
    pub listen_app: Option<String>,
    /// Volume of the original voice (listened application, other side of a
    /// call) while its translation plays, in percent of its own level (5 at
    /// least).
    pub original_volume: u8,
    /// Monthly spending cap in micro-dollars; `null` when disabled.
    pub monthly_cap_usd_micros: Option<u64>,
    /// Daily spending threshold in micro-dollars; `null` when disabled.
    pub daily_cap_usd_micros: Option<u64>,
    /// Whether reaching the monthly cap stops translation.
    pub stop_at_cap: bool,
    /// Whether a threshold reached shows a notification.
    pub notify_spending: bool,
    /// Whether the application looks for its own updates.
    pub check_updates: bool,
    /// Display currency; `null` follows the Windows region.
    pub currency: Option<String>,
    /// Interface language; `null` follows the Windows display language.
    pub ui_language: Option<String>,
    /// Languages chosen recently, most recent first.
    pub recent_languages: Vec<String>,
    /// Favourite languages, in the user's order.
    pub favorite_languages: Vec<String>,
    /// Favourite voices, in the user's order.
    pub favorite_voices: Vec<String>,
    /// Whether the floating pill is shown while translating.
    pub pill_visible: bool,
    /// Speaker mode.
    pub speaker_mode: bool,
    /// Volume of the translation played to the user, in percent.
    pub translation_volume: u8,
    /// Whether the user hears their own translation.
    pub hear_own_translation: bool,
    /// Colour theme of the windows.
    pub theme: ThemeDto,
    /// Whether the first-use walkthrough was finished or skipped.
    pub onboarding_done: bool,
    /// Whether the user accepted the consent notice.
    pub consent_accepted: bool,
    /// API key the next connection uses.
    pub active_key: KeySlotDto,
    /// Where the "speak" mode's translation goes.
    pub speak_output: SpeakOutputDto,
    /// How the "speak" mode plays on a device.
    pub speak_playback: SpeakPlaybackDto,
    /// Whether the microphone closes while the "speak" mode's translation
    /// plays continuously on a device.
    pub speak_echo_guard: bool,
    /// Name of the folder last used to save a recording (its last part
    /// only, never the full path, which holds the Windows user name);
    /// `null` until a recording is saved.
    pub recording_folder: Option<String>,
    /// What closing the main window does.
    pub close_action: CloseActionDto,
    /// How much the floating bubble shows.
    pub bubble_style: BubbleStyleDto,
    /// How the user receives the others: voice, text or both.
    pub received_as: ReceivedAsDto,
    /// Whether the main window shows its text panel.
    pub text_panel_open: bool,
    /// Whether the subtitle band is asked for.
    pub subtitles_shown: bool,
    /// Whether the subtitle band stays above the other windows.
    pub subtitles_pinned: bool,
    /// Whether the subtitle band also shows what the user says.
    pub subtitles_own_words: bool,
    /// Mode the application starts in.
    pub start_mode: StartModeDto,
    /// Global shortcut that switches translation; `null` when disabled.
    pub toggle_shortcut: Option<String>,
    /// Global shortcut that pauses or resumes translation; `null` when
    /// disabled.
    pub pause_shortcut: Option<String>,
    /// Global shortcut that opens or closes the floating typed translation;
    /// `null` when disabled.
    pub typed_shortcut: Option<String>,
    /// Whether the floating typed translation stays above the other windows.
    pub typed_pinned: bool,
}

/// What the interface shows of a folder: its own name; for a drive root
/// (which has none, and names no user) the whole path; for the root of a
/// network share its name only, never the computer that holds it.
fn folder_display_name(folder: &Path) -> String {
    if let Some(name) = folder.file_name() {
        return name.to_string_lossy().into_owned();
    }
    match folder.components().next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::UNC(_, share) | Prefix::VerbatimUNC(_, share) => {
                share.to_string_lossy().into_owned()
            }
            _ => folder.to_string_lossy().into_owned(),
        },
        _ => folder.to_string_lossy().into_owned(),
    }
}

impl From<&Settings> for SettingsDto {
    fn from(settings: &Settings) -> Self {
        Self {
            languages: settings.languages.as_ref().map(Into::into),
            voice_outbound: (&settings.voice_outbound).into(),
            voice_inbound: (&settings.voice_inbound).into(),
            call_scope: settings.call_scope.into(),
            microphone: settings
                .microphone
                .as_ref()
                .map(|id| id.as_str().to_owned()),
            headphones: settings
                .headphones
                .as_ref()
                .map(|id| id.as_str().to_owned()),
            call_app: settings.call_app.as_ref().map(|id| id.as_str().to_owned()),
            listen_app: settings
                .listen_app
                .as_ref()
                .map(|id| id.as_str().to_owned()),
            original_volume: settings.original_volume.percent(),
            monthly_cap_usd_micros: settings.monthly_cap.map(|cap| cap.0),
            daily_cap_usd_micros: settings.daily_cap.map(|cap| cap.0),
            stop_at_cap: settings.stop_at_cap,
            notify_spending: settings.notify_spending,
            check_updates: settings.check_updates,
            currency: settings.currency.as_ref().map(|c| c.as_str().to_owned()),
            ui_language: settings.ui_language.as_ref().map(|l| l.as_str().to_owned()),
            recent_languages: settings
                .recent_languages
                .iter()
                .map(|l| l.as_str().to_owned())
                .collect(),
            favorite_languages: settings
                .favorite_languages
                .iter()
                .map(|l| l.as_str().to_owned())
                .collect(),
            favorite_voices: settings
                .favorite_voices
                .iter()
                .map(|name| name.as_str().to_owned())
                .collect(),
            pill_visible: settings.pill_visible,
            speaker_mode: settings.speaker_mode,
            translation_volume: settings.translation_volume.percent(),
            hear_own_translation: settings.hear_own_translation,
            theme: settings.theme.into(),
            onboarding_done: settings.onboarding_done,
            consent_accepted: settings.consent_accepted,
            active_key: settings.active_key.into(),
            speak_output: (&settings.speak_output).into(),
            speak_playback: settings.speak_playback.into(),
            speak_echo_guard: settings.speak_echo_guard,
            recording_folder: settings
                .recording_folder
                .as_deref()
                .map(folder_display_name),
            close_action: settings.close_action.into(),
            bubble_style: settings.bubble_style.into(),
            received_as: settings.received_as.into(),
            text_panel_open: settings.text_panel_open,
            subtitles_shown: settings.subtitles.shown,
            subtitles_pinned: settings.subtitles.pinned,
            subtitles_own_words: settings.subtitles.own_words,
            start_mode: settings.start_mode.into(),
            toggle_shortcut: settings
                .toggle_shortcut
                .as_ref()
                .map(|keys| keys.as_str().to_owned()),
            pause_shortcut: settings
                .pause_shortcut
                .as_ref()
                .map(|keys| keys.as_str().to_owned()),
            typed_shortcut: settings
                .typed_shortcut
                .as_ref()
                .map(|keys| keys.as_str().to_owned()),
            typed_pinned: settings.typed_pinned,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn voice_is_tagged_both_ways() {
        let prebuilt: VoiceDto =
            serde_json::from_value(json!({ "kind": "prebuilt", "name": "Kore" })).unwrap();
        assert_eq!(
            prebuilt,
            VoiceDto::Prebuilt {
                name: "Kore".to_owned()
            }
        );
        assert_eq!(
            serde_json::to_value(VoiceDto::Reproduced).unwrap(),
            json!({ "kind": "reproduced" })
        );
    }

    #[test]
    fn default_settings_have_no_languages() {
        let dto = SettingsDto::from(&Settings::default());
        assert_eq!(dto.languages, None);
        assert_eq!(dto.translation_volume, 100);
        assert_eq!(dto.theme, ThemeDto::System);
        assert_eq!(dto.listen_app, None);
        assert_eq!(dto.original_volume, 25);
        assert_eq!(dto.call_scope, CallScopeDto::Other);
    }

    #[test]
    fn first_use_flags_are_sent_in_camel_case() {
        let settings = Settings {
            onboarding_done: true,
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsDto::from(&settings)).unwrap();
        assert_eq!(json["onboardingDone"], json!(true));
        assert_eq!(json["consentAccepted"], json!(false));
    }

    #[test]
    fn speak_settings_are_sent_without_the_folder_path() {
        let settings = Settings {
            recording_folder: Some(["C:\\", "Users", "someone", "Recordings"].iter().collect()),
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsDto::from(&settings)).unwrap();
        assert_eq!(json["recordingFolder"], json!("Recordings"));
        assert!(!json.to_string().contains("someone"));
        assert_eq!(
            json["speakOutput"],
            json!({ "kind": "device", "deviceId": null })
        );
        assert_eq!(json["speakPlayback"], json!("continuous"));
        assert_eq!(json["speakEchoGuard"], json!(true));
        assert_eq!(
            SettingsDto::from(&Settings::default()).recording_folder,
            None
        );
    }

    #[test]
    fn a_drive_root_is_shown_whole() {
        assert_eq!(folder_display_name(Path::new("D:\\")), "D:\\");
    }

    #[test]
    fn a_share_root_names_the_share_not_the_host() {
        for root in [
            "\\\\nas-host\\Recordings\\",
            "\\\\nas-host\\Recordings",
            "\\\\?\\UNC\\nas-host\\Recordings\\",
        ] {
            assert_eq!(folder_display_name(Path::new(root)), "Recordings", "{root}");
        }
        assert_eq!(
            folder_display_name(Path::new("\\\\nas-host\\Recordings\\Talks")),
            "Talks"
        );
    }

    #[test]
    fn window_settings_are_sent_in_camel_case() {
        let json = serde_json::to_value(SettingsDto::from(&Settings::default())).unwrap();
        assert_eq!(json["favoriteLanguages"], json!([]));
        assert_eq!(json["favoriteVoices"], json!([]));
        assert_eq!(json["closeAction"], json!("tray"));
        assert_eq!(json["bubbleStyle"], json!("full"));
        let quit: CloseActionDto = serde_json::from_value(json!("quit")).unwrap();
        assert_eq!(CloseAction::from(quit), CloseAction::Quit);
    }

    #[test]
    fn spending_start_and_shortcut_are_sent_in_camel_case() {
        let json = serde_json::to_value(SettingsDto::from(&Settings::default())).unwrap();
        assert_eq!(json["dailyCapUsdMicros"], json!(null));
        assert_eq!(json["stopAtCap"], json!(true));
        assert_eq!(json["notifySpending"], json!(true));
        assert_eq!(json["checkUpdates"], json!(true));
        assert_eq!(json["startMode"], json!("call"));
        assert_eq!(json["toggleShortcut"], json!("Ctrl+Alt+T"));
        assert_eq!(json["pauseShortcut"], json!("Ctrl+Alt+P"));
        assert_eq!(json["typedShortcut"], json!("Ctrl+Alt+K"));
        assert_eq!(json["typedPinned"], json!(true));
        assert_eq!(json["voiceOutbound"], json!({ "kind": "reproduced" }));
        assert_eq!(json["voiceInbound"], json!({ "kind": "reproduced" }));
    }

    #[test]
    fn theme_uses_lower_case_names() {
        assert_eq!(serde_json::to_value(ThemeDto::Dark).unwrap(), json!("dark"));
        let light: ThemeDto = serde_json::from_value(json!("light")).unwrap();
        assert_eq!(Theme::from(light), Theme::Light);
    }
}
