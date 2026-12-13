//! User settings (never the API key).

use anyvox_core::config::languages::LanguagePair;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::theme::Theme;
use anyvox_core::config::voices::VoiceChoice;
use serde::{Deserialize, Serialize};

use crate::dto::api_keys::KeySlotDto;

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

/// User settings, as the interface sees them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    /// Selected languages, unset until the user chooses.
    pub languages: Option<LanguagePairDto>,
    /// Voice of the translated speech.
    pub voice: VoiceDto,
    /// Whether the outbound direction takes part in the global switch.
    pub outbound_enabled: bool,
    /// Whether the inbound direction takes part in the global switch.
    pub inbound_enabled: bool,
    /// Microphone; `null` follows the system default.
    pub microphone: Option<String>,
    /// Headphones; `null` follows the system default.
    pub headphones: Option<String>,
    /// Call application captured for the inbound direction.
    pub call_app: Option<String>,
    /// Application translated in "listen" mode.
    pub listen_app: Option<String>,
    /// Volume of the listened application while its translation plays,
    /// in percent of its own level (5 at least).
    pub listen_volume: u8,
    /// Monthly spending cap in micro-dollars; `null` when disabled.
    pub monthly_cap_usd_micros: Option<u64>,
    /// Display currency; `null` follows the Windows region.
    pub currency: Option<String>,
    /// Interface language; `null` follows the Windows display language.
    pub ui_language: Option<String>,
    /// Languages chosen recently, most recent first.
    pub recent_languages: Vec<String>,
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
}

impl From<&Settings> for SettingsDto {
    fn from(settings: &Settings) -> Self {
        Self {
            languages: settings.languages.as_ref().map(Into::into),
            voice: (&settings.voice).into(),
            outbound_enabled: settings.outbound_enabled,
            inbound_enabled: settings.inbound_enabled,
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
            listen_volume: settings.listen_volume.percent(),
            monthly_cap_usd_micros: settings.monthly_cap.map(|cap| cap.0),
            currency: settings.currency.as_ref().map(|c| c.as_str().to_owned()),
            ui_language: settings.ui_language.as_ref().map(|l| l.as_str().to_owned()),
            recent_languages: settings
                .recent_languages
                .iter()
                .map(|l| l.as_str().to_owned())
                .collect(),
            pill_visible: settings.pill_visible,
            speaker_mode: settings.speaker_mode,
            translation_volume: settings.translation_volume.percent(),
            hear_own_translation: settings.hear_own_translation,
            theme: settings.theme.into(),
            onboarding_done: settings.onboarding_done,
            consent_accepted: settings.consent_accepted,
            active_key: settings.active_key.into(),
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
        assert_eq!(dto.listen_volume, 25);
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
    fn theme_uses_lower_case_names() {
        assert_eq!(serde_json::to_value(ThemeDto::Dark).unwrap(), json!("dark"));
        let light: ThemeDto = serde_json::from_value(json!("light")).unwrap();
        assert_eq!(Theme::from(light), Theme::Light);
    }
}
