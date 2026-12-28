//! On-disk shape of the settings file, version 1.
//!
//! Kept apart from the core's [`Settings`] so the file format can evolve with
//! explicit migrations. Reading is lenient field by field: a missing or
//! invalid value falls back to its default instead of losing the whole file.

use anyvox_core::config::bubble_style::BubbleStyle;
use anyvox_core::config::close_action::CloseAction;
use anyvox_core::config::currency::CurrencyCode;
use anyvox_core::config::favorite_languages::normalize_favorites;
use anyvox_core::config::favorite_voices::normalize_favorite_voices;
use anyvox_core::config::key_slot::KeySlot;
use anyvox_core::config::languages::{LanguageCode, LanguagePair};
use anyvox_core::config::received_as::ReceivedAs;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::shortcut::Shortcut;
use anyvox_core::config::start_mode::StartMode;
use anyvox_core::config::subtitles::SubtitleBand;
use anyvox_core::config::theme::Theme;
use anyvox_core::config::voices::VoiceName;
use anyvox_core::config::volume::Volume;
use anyvox_core::metrics::budget::normalized;
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::ports::app_audio::AppId;
use anyvox_core::ports::devices::DeviceId;
use serde::{Deserialize, Serialize};

use std::path::PathBuf;

use crate::settings_migration::{
    call_scope_name, read_call_scope, read_original_volume, read_voice,
};
use crate::settings_speak::{
    read_speak_output, read_speak_playback, speak_output_fields, speak_playback_name,
};
use crate::settings_voice::VoiceV1;

/// Schema version written by this module.
pub(crate) const SCHEMA_VERSION: u32 = 1;

// Bumping the core's settings version requires a new schema and a migration here.
const _: () = assert!(Settings::CURRENT_VERSION == SCHEMA_VERSION);

/// Just enough of the file to decide how to read the rest.
#[derive(Deserialize)]
pub(crate) struct VersionHeader {
    pub(crate) version: Option<u32>,
}

/// Settings file, version 1.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct SettingsV1 {
    version: u32,
    languages: Option<LanguagePairV1>,
    /// Voice the other side hears; absent in files written when it was
    /// named `voice`.
    voice_outbound: Option<VoiceV1>,
    /// Voice the user hears; absent (the voice reproduced) in files written
    /// while it could not be chosen. Neither the former single `voice` nor
    /// the former `voice_inbound` (files written before it could no longer
    /// be chosen, never read: the voice heard starts again from the one
    /// reproduced) applies to it.
    voice_heard: Option<VoiceV1>,
    /// Former single voice, read only.
    #[serde(skip_serializing)]
    voice: Option<VoiceV1>,
    /// `"both"`, `"mine"` or `"other"`; absent in files written before it
    /// replaced the two booleans below.
    call_scope: Option<String>,
    /// Former shape of `call_scope`, read only.
    #[serde(skip_serializing)]
    outbound_enabled: Option<bool>,
    #[serde(skip_serializing)]
    inbound_enabled: Option<bool>,
    microphone: Option<String>,
    headphones: Option<String>,
    call_app: Option<String>,
    /// Spending thresholds; absent, `null` or zero: none.
    monthly_cap_usd_micros: Option<u64>,
    daily_cap_usd_micros: Option<u64>,
    stop_at_cap: bool,
    notify_spending: bool,
    check_updates: bool,
    currency: Option<String>,
    ui_language: Option<String>,
    recent_languages: Vec<String>,
    pill_visible: bool,
    speaker_mode: bool,
    translation_volume_percent: u8,
    hear_own_translation: bool,
    theme: String,
    // Added after version 1 shipped: a file without them reads as `false`
    // (`#[serde(default)]` above), so no new schema version is needed.
    onboarding_done: bool,
    consent_accepted: bool,
    /// `"free"` or `"paid"`; absent in files written before it existed.
    active_key: String,
    /// "Listen" mode; absent in files written before it existed (then the
    /// defaults: no application, 25 %).
    listen_app: Option<String>,
    /// Own volume of the voice under its translation (voice-over).
    original_volume_percent: Option<u8>,
    /// Former name of `original_volume_percent`, read only.
    #[serde(skip_serializing)]
    listen_volume_percent: Option<u8>,
    /// "Speak" mode (see [`crate::settings_speak`]); absent in files
    /// written before it existed (then the defaults).
    speak_output: String,
    speak_device: Option<String>,
    speak_playback: String,
    speak_echo_guard: bool,
    /// Folder last used to save a recording; a path that is not valid
    /// Unicode is not kept.
    recording_folder: Option<String>,
    /// Favourite languages, in the user's order; absent in files written
    /// before they existed (then none).
    favorite_languages: Vec<String>,
    /// Favourite voices, in the user's order; absent in files written
    /// before they existed (then none).
    favorite_voices: Vec<String>,
    /// `"tray"` or `"quit"`; absent in files written before it existed
    /// (then `"tray"`).
    close_action: String,
    /// `"full"` or `"compact"`; absent in files written before it existed
    /// (then `"full"`).
    bubble_style: String,
    /// `"voice"`, `"voice_and_text"` or `"text"`; absent in files written
    /// before it existed (then `"voice"`).
    received_as: String,
    text_panel_open: bool,
    subtitles_shown: bool,
    /// Absent in files written before it existed (then `true`).
    subtitles_pinned: bool,
    subtitles_own_words: bool,
    /// `"call"`, `"listen"` or `"speak"`; absent in files written before it
    /// existed (then `"call"`).
    start_mode: String,
    /// Global shortcut; absent: the default one, `null`: none.
    toggle_shortcut: Option<String>,
    /// Global shortcut pausing translation; absent: the default one,
    /// `null`: none.
    pause_shortcut: Option<String>,
    /// Global shortcut of the floating typed translation; absent: the
    /// default one, `null`: none.
    typed_shortcut: Option<String>,
    /// Absent in files written before it existed (then `true`).
    typed_pinned: bool,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct LanguagePairV1 {
    mine: String,
    theirs: String,
}

impl Default for SettingsV1 {
    /// Fields missing from a file: the defaults, except those whose absence
    /// tells an older file (read through [`crate::settings_migration`]).
    fn default() -> Self {
        Self {
            call_scope: None,
            original_volume_percent: None,
            voice_outbound: None,
            ..Self::from(&Settings::default())
        }
    }
}

impl From<&Settings> for SettingsV1 {
    fn from(s: &Settings) -> Self {
        Self {
            version: SCHEMA_VERSION,
            languages: s.languages.as_ref().map(|pair| LanguagePairV1 {
                mine: pair.mine.as_str().to_owned(),
                theirs: pair.theirs.as_str().to_owned(),
            }),
            voice_outbound: Some(VoiceV1::from(&s.voice_outbound)),
            voice_heard: Some(VoiceV1::from(&s.voice_inbound)),
            voice: None,
            call_scope: Some(call_scope_name(s.call_scope).to_owned()),
            outbound_enabled: None,
            inbound_enabled: None,
            microphone: s.microphone.as_ref().map(|id| id.as_str().to_owned()),
            headphones: s.headphones.as_ref().map(|id| id.as_str().to_owned()),
            call_app: s.call_app.as_ref().map(|id| id.as_str().to_owned()),
            monthly_cap_usd_micros: s.monthly_cap.map(|cap| cap.0),
            daily_cap_usd_micros: s.daily_cap.map(|cap| cap.0),
            stop_at_cap: s.stop_at_cap,
            notify_spending: s.notify_spending,
            check_updates: s.check_updates,
            currency: s.currency.as_ref().map(|code| code.as_str().to_owned()),
            ui_language: s.ui_language.as_ref().map(|code| code.as_str().to_owned()),
            recent_languages: s
                .recent_languages
                .iter()
                .map(|code| code.as_str().to_owned())
                .collect(),
            pill_visible: s.pill_visible,
            speaker_mode: s.speaker_mode,
            translation_volume_percent: s.translation_volume.percent(),
            hear_own_translation: s.hear_own_translation,
            theme: theme_name(s.theme).to_owned(),
            onboarding_done: s.onboarding_done,
            consent_accepted: s.consent_accepted,
            active_key: key_slot_name(s.active_key).to_owned(),
            listen_app: s.listen_app.as_ref().map(|id| id.as_str().to_owned()),
            original_volume_percent: Some(s.original_volume.percent()),
            listen_volume_percent: None,
            speak_output: speak_output_fields(&s.speak_output).0.to_owned(),
            speak_device: speak_output_fields(&s.speak_output).1,
            speak_playback: speak_playback_name(s.speak_playback).to_owned(),
            speak_echo_guard: s.speak_echo_guard,
            recording_folder: s
                .recording_folder
                .as_ref()
                .and_then(|path| path.to_str())
                .map(str::to_owned),
            favorite_languages: s
                .favorite_languages
                .iter()
                .map(|code| code.as_str().to_owned())
                .collect(),
            favorite_voices: s
                .favorite_voices
                .iter()
                .map(|name| name.as_str().to_owned())
                .collect(),
            close_action: close_action_name(s.close_action).to_owned(),
            bubble_style: bubble_style_name(s.bubble_style).to_owned(),
            received_as: received_as_name(s.received_as).to_owned(),
            text_panel_open: s.text_panel_open,
            subtitles_shown: s.subtitles.shown,
            subtitles_pinned: s.subtitles.pinned,
            subtitles_own_words: s.subtitles.own_words,
            start_mode: start_mode_name(s.start_mode).to_owned(),
            toggle_shortcut: s
                .toggle_shortcut
                .as_ref()
                .map(|keys| keys.as_str().to_owned()),
            pause_shortcut: s
                .pause_shortcut
                .as_ref()
                .map(|keys| keys.as_str().to_owned()),
            typed_shortcut: s
                .typed_shortcut
                .as_ref()
                .map(|keys| keys.as_str().to_owned()),
            typed_pinned: s.typed_pinned,
        }
    }
}

impl SettingsV1 {
    /// Converts to the core's settings; invalid values become defaults.
    pub(crate) fn into_settings(self) -> Settings {
        let defaults = Settings::default();
        let non_empty = |id: Option<String>| id.filter(|v| !v.trim().is_empty());
        Settings {
            version: Settings::CURRENT_VERSION,
            languages: self.languages.and_then(|pair| {
                Some(LanguagePair {
                    mine: LanguageCode::new(pair.mine)?,
                    theirs: LanguageCode::new(pair.theirs)?,
                })
            }),
            voice_outbound: read_voice(self.voice_outbound.as_ref(), self.voice.as_ref()),
            voice_inbound: read_voice(self.voice_heard.as_ref(), None),
            call_scope: read_call_scope(
                self.call_scope.as_deref(),
                self.outbound_enabled,
                self.inbound_enabled,
            ),
            microphone: non_empty(self.microphone).map(DeviceId::new),
            headphones: non_empty(self.headphones).map(DeviceId::new),
            call_app: non_empty(self.call_app).map(AppId::new),
            monthly_cap: normalized(self.monthly_cap_usd_micros.map(UsdMicros)),
            daily_cap: normalized(self.daily_cap_usd_micros.map(UsdMicros)),
            stop_at_cap: self.stop_at_cap,
            notify_spending: self.notify_spending,
            check_updates: self.check_updates,
            currency: self.currency.as_deref().and_then(CurrencyCode::new),
            ui_language: self.ui_language.and_then(LanguageCode::new),
            recent_languages: self
                .recent_languages
                .into_iter()
                .filter_map(LanguageCode::new)
                .collect(),
            pill_visible: self.pill_visible,
            speaker_mode: self.speaker_mode,
            translation_volume: Volume::from_percent(self.translation_volume_percent),
            hear_own_translation: self.hear_own_translation,
            theme: parse_theme(&self.theme).unwrap_or(defaults.theme),
            onboarding_done: self.onboarding_done,
            consent_accepted: self.consent_accepted,
            active_key: parse_key_slot(&self.active_key).unwrap_or(defaults.active_key),
            listen_app: non_empty(self.listen_app).map(AppId::new),
            original_volume: read_original_volume(
                self.original_volume_percent,
                self.listen_volume_percent,
            ),
            speak_output: read_speak_output(&self.speak_output, self.speak_device),
            speak_playback: read_speak_playback(&self.speak_playback),
            speak_echo_guard: self.speak_echo_guard,
            recording_folder: non_empty(self.recording_folder).map(PathBuf::from),
            favorite_languages: normalize_favorites(
                self.favorite_languages
                    .into_iter()
                    .filter_map(LanguageCode::new),
            ),
            favorite_voices: normalize_favorite_voices(
                self.favorite_voices.into_iter().filter_map(VoiceName::new),
            ),
            close_action: parse_close_action(&self.close_action).unwrap_or(defaults.close_action),
            bubble_style: parse_bubble_style(&self.bubble_style).unwrap_or(defaults.bubble_style),
            received_as: parse_received_as(&self.received_as).unwrap_or(defaults.received_as),
            text_panel_open: self.text_panel_open,
            subtitles: SubtitleBand {
                shown: self.subtitles_shown,
                pinned: self.subtitles_pinned,
                own_words: self.subtitles_own_words,
            },
            start_mode: parse_start_mode(&self.start_mode).unwrap_or(defaults.start_mode),
            // Invalid text is the default; only `null` means none.
            toggle_shortcut: self
                .toggle_shortcut
                .map(|keys| Shortcut::new(keys).unwrap_or_default()),
            // Same rule: invalid text is the default; only `null` means none.
            pause_shortcut: self
                .pause_shortcut
                .map(|keys| Shortcut::new(keys).unwrap_or_else(Shortcut::default_pause)),
            typed_shortcut: self
                .typed_shortcut
                .map(|keys| Shortcut::new(keys).unwrap_or_else(Shortcut::default_typed)),
            typed_pinned: self.typed_pinned,
        }
    }
}

fn theme_name(theme: Theme) -> &'static str {
    match theme {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

fn parse_theme(name: &str) -> Option<Theme> {
    match name {
        "system" => Some(Theme::System),
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    }
}

fn close_action_name(action: CloseAction) -> &'static str {
    match action {
        CloseAction::Tray => "tray",
        CloseAction::Quit => "quit",
    }
}

fn parse_close_action(name: &str) -> Option<CloseAction> {
    match name {
        "tray" => Some(CloseAction::Tray),
        "quit" => Some(CloseAction::Quit),
        _ => None,
    }
}

fn bubble_style_name(style: BubbleStyle) -> &'static str {
    match style {
        BubbleStyle::Full => "full",
        BubbleStyle::Compact => "compact",
    }
}

fn parse_bubble_style(name: &str) -> Option<BubbleStyle> {
    match name {
        "full" => Some(BubbleStyle::Full),
        "compact" => Some(BubbleStyle::Compact),
        _ => None,
    }
}

fn received_as_name(received: ReceivedAs) -> &'static str {
    match received {
        ReceivedAs::Voice => "voice",
        ReceivedAs::VoiceAndText => "voice_and_text",
        ReceivedAs::Text => "text",
    }
}

fn parse_received_as(name: &str) -> Option<ReceivedAs> {
    match name {
        "voice" => Some(ReceivedAs::Voice),
        "voice_and_text" => Some(ReceivedAs::VoiceAndText),
        "text" => Some(ReceivedAs::Text),
        _ => None,
    }
}

fn start_mode_name(mode: StartMode) -> &'static str {
    match mode {
        StartMode::Call => "call",
        StartMode::Listen => "listen",
        StartMode::Speak => "speak",
    }
}

fn parse_start_mode(name: &str) -> Option<StartMode> {
    match name {
        "call" => Some(StartMode::Call),
        "listen" => Some(StartMode::Listen),
        "speak" => Some(StartMode::Speak),
        _ => None,
    }
}

fn key_slot_name(slot: KeySlot) -> &'static str {
    match slot {
        KeySlot::Free => "free",
        KeySlot::Paid => "paid",
    }
}

fn parse_key_slot(name: &str) -> Option<KeySlot> {
    match name {
        "free" => Some(KeySlot::Free),
        "paid" => Some(KeySlot::Paid),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::config::call_scope::CallScope;
    use anyvox_core::config::speak::{SpeakOutput, SpeakPlayback};
    use anyvox_core::config::voices::VoiceChoice;

    fn read(json: &str) -> Settings {
        serde_json::from_str::<SettingsV1>(json)
            .unwrap()
            .into_settings()
    }

    #[test]
    fn the_former_single_voice_is_the_one_the_other_side_hears() {
        let voice = |name: &str| VoiceChoice::Prebuilt(VoiceName::new(name).unwrap());
        let former = r#""voice": { "kind": "prebuilt", "name": "Kore" }"#;
        let settings = read(&format!(r#"{{ "version": 1, {former} }}"#));
        assert_eq!(settings.voice_outbound, voice("Kore"));
        // The new field wins.
        let settings = read(&format!(
            r#"{{ {former}, "voice_outbound": {{ "kind": "prebuilt", "name": "Puck" }} }}"#
        ));
        assert_eq!(settings.voice_outbound, voice("Puck"));
        // Never written again.
        let written = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert!(written.get("voice").is_none());
        assert!(written.get("voice_outbound").is_some());
        // The voice heard stays the one reproduced.
        assert_eq!(settings.voice_inbound, VoiceChoice::Reproduced);
    }

    #[test]
    fn the_voice_heard_is_read_when_present_and_reproduced_otherwise() {
        let puck = VoiceChoice::Prebuilt(VoiceName::new("Puck").unwrap());
        assert_eq!(read("{}").voice_inbound, VoiceChoice::Reproduced);
        let chosen = read(r#"{ "voice_heard": { "kind": "prebuilt", "name": "Puck" } }"#);
        assert_eq!(chosen.voice_inbound, puck);
        assert_eq!(chosen.voice_outbound, VoiceChoice::Reproduced);
        let blank = read(r#"{ "voice_heard": { "kind": "prebuilt", "name": " " } }"#);
        assert_eq!(blank.voice_inbound, VoiceChoice::Reproduced);
        let written = serde_json::to_value(SettingsV1::from(&chosen)).unwrap();
        assert_eq!(
            written["voice_heard"],
            serde_json::json!({ "kind": "prebuilt", "name": "Puck" })
        );
        assert!(written.get("voice_inbound").is_none());
        // The former field, from before the choice was taken away, is not
        // read: the voice heard starts again from the one reproduced.
        let former = read(r#"{ "voice_inbound": { "kind": "prebuilt", "name": "Puck" } }"#);
        assert_eq!(former.voice_inbound, VoiceChoice::Reproduced);
    }

    #[test]
    fn an_absent_shortcut_is_the_default_and_null_is_none() {
        let shortcut = |json| read(json).toggle_shortcut;
        assert_eq!(shortcut("{}"), Some(Shortcut::default()));
        assert_eq!(shortcut(r#"{ "toggle_shortcut": null }"#), None);
        assert_eq!(
            shortcut(r#"{ "toggle_shortcut": " " }"#),
            Some(Shortcut::default())
        );
        assert_eq!(
            shortcut(r#"{ "toggle_shortcut": "Ctrl+F9" }"#),
            Shortcut::new("Ctrl+F9")
        );
    }

    #[test]
    fn an_absent_typed_shortcut_is_the_default_and_null_is_none() {
        let shortcut = |json| read(json).typed_shortcut;
        assert_eq!(shortcut("{}"), Some(Shortcut::default_typed()));
        assert_eq!(shortcut(r#"{ "typed_shortcut": null }"#), None);
        assert_eq!(
            shortcut(r#"{ "typed_shortcut": " " }"#),
            Some(Shortcut::default_typed())
        );
        assert!(read("{}").typed_pinned, "pinned in older files");
        assert!(!read(r#"{ "typed_pinned": false }"#).typed_pinned);
    }

    #[test]
    fn an_absent_pause_shortcut_is_the_default_and_null_is_none() {
        let shortcut = |json| read(json).pause_shortcut;
        assert_eq!(shortcut("{}"), Some(Shortcut::default_pause()));
        assert_eq!(shortcut(r#"{ "pause_shortcut": null }"#), None);
        assert_eq!(
            shortcut(r#"{ "pause_shortcut": " " }"#),
            Some(Shortcut::default_pause())
        );
        assert_eq!(
            shortcut(r#"{ "pause_shortcut": "Ctrl+F8" }"#),
            Shortcut::new("Ctrl+F8")
        );
    }

    #[test]
    fn spending_and_start_mode_default_when_absent_or_invalid() {
        let settings = read(r#"{ "monthly_cap_usd_micros": 0, "start_mode": "try_voice" }"#);
        assert_eq!((settings.monthly_cap, settings.daily_cap), (None, None));
        assert!(settings.stop_at_cap && settings.notify_spending);
        assert!(settings.check_updates);
        assert_eq!(settings.start_mode, StartMode::Call);
    }

    #[test]
    fn invalid_values_fall_back_to_defaults() {
        let json = r#"{
            "version": 1,
            "languages": { "mine": "fr", "theirs": "" },
            "voice": { "kind": "prebuilt", "name": "  " },
            "microphone": "",
            "currency": "EURO",
            "recent_languages": ["fr", "pt BR", "en"],
            "translation_volume_percent": 250,
            "theme": "sepia"
        }"#;
        let settings = serde_json::from_str::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(settings.languages, None);
        assert_eq!(settings.voice_outbound, VoiceChoice::Reproduced);
        assert_eq!(settings.voice_inbound, VoiceChoice::Reproduced);
        assert_eq!(settings.microphone, None);
        assert_eq!(settings.currency, None);
        assert_eq!(
            settings.recent_languages,
            vec![
                LanguageCode::new("fr").unwrap(),
                LanguageCode::new("en").unwrap()
            ]
        );
        assert_eq!(settings.translation_volume, Volume::MAX);
        assert_eq!(settings.theme, Theme::System);
        assert!(settings.pill_visible, "missing fields keep their defaults");
    }

    #[test]
    fn malformed_language_codes_fall_back_to_defaults() {
        let json = r#"{
            "version": 1,
            "languages": { "mine": "fr", "theirs": "<b>" },
            "ui_language": "fr_FR",
            "recent_languages": ["x", "en", "pt-BR-"]
        }"#;
        let settings = serde_json::from_str::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        let defaults = Settings::default();
        assert_eq!(settings.languages, defaults.languages);
        assert_eq!(settings.ui_language, defaults.ui_language);
        assert_eq!(
            settings.recent_languages,
            vec![LanguageCode::new("en").unwrap()]
        );
    }

    #[test]
    fn file_without_first_use_fields_reads_them_as_not_done() {
        // A version 1 file written before these fields existed.
        let json = r#"{
            "version": 1,
            "languages": { "mine": "fr", "theirs": "en" },
            "theme": "dark"
        }"#;
        let settings = serde_json::from_str::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert!(!settings.onboarding_done);
        assert!(!settings.consent_accepted);
        assert_eq!(settings.theme, Theme::Dark, "the rest is kept");
    }

    #[test]
    fn first_use_fields_are_written_under_their_names() {
        let settings = Settings {
            onboarding_done: true,
            consent_accepted: true,
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert_eq!(json["onboarding_done"], true);
        assert_eq!(json["consent_accepted"], true);
        let back = serde_json::from_value::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(back, settings);
    }

    #[test]
    fn active_key_round_trips_and_defaults_to_free() {
        let settings = Settings {
            active_key: KeySlot::Paid,
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert_eq!(json["active_key"], "paid");
        let back = serde_json::from_value::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(back.active_key, KeySlot::Paid);

        // Written before the field existed, or with an unknown value.
        for json in [
            r#"{ "version": 1 }"#,
            r#"{ "version": 1, "active_key": "gold" }"#,
        ] {
            let settings = serde_json::from_str::<SettingsV1>(json)
                .unwrap()
                .into_settings();
            assert_eq!(settings.active_key, KeySlot::Free, "{json}");
        }
    }

    #[test]
    fn listen_settings_round_trip_default_and_floor() {
        let settings = Settings {
            listen_app: Some(AppId::new(r"c:\apps\player.exe")),
            original_volume: Volume::from_percent(40),
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert_eq!(json["original_volume_percent"], 40);
        assert!(json.get("listen_volume_percent").is_none(), "former name");
        let back = serde_json::from_value::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(back, settings);

        let old = serde_json::from_str::<SettingsV1>(r#"{ "version": 1 }"#)
            .unwrap()
            .into_settings();
        assert_eq!(old.listen_app, None);
        assert_eq!(old.original_volume.percent(), 25);

        let low = serde_json::from_str::<SettingsV1>(
            r#"{ "version": 1, "listen_volume_percent": 1, "listen_app": " " }"#,
        )
        .unwrap()
        .into_settings();
        assert_eq!(low.original_volume.percent(), 5);
        assert_eq!(low.listen_app, None);
    }

    #[test]
    fn call_scope_round_trips_and_replaces_the_booleans() {
        let settings = Settings {
            call_scope: CallScope::Other,
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert_eq!(json["call_scope"], "other");
        assert!(json.get("outbound_enabled").is_none(), "former shape");
        assert!(json.get("inbound_enabled").is_none(), "former shape");
        let back = serde_json::from_value::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(back, settings);
    }

    #[test]
    fn file_of_the_former_shape_is_migrated() {
        let json = r#"{
            "version": 1,
            "outbound_enabled": false,
            "inbound_enabled": true,
            "listen_volume_percent": 60
        }"#;
        let settings = serde_json::from_str::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(settings.call_scope, CallScope::Other);
        assert_eq!(settings.original_volume.percent(), 60);
        // Written back in the new shape only.
        let json = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert_eq!(json["call_scope"], "other");
        assert_eq!(json["original_volume_percent"], 60);
    }

    #[test]
    fn invalid_call_scope_is_replaced() {
        let cases = [
            (
                r#"{ "version": 1, "call_scope": "theirs", "inbound_enabled": false }"#,
                CallScope::Other,
            ),
            (
                r#"{ "version": 1, "outbound_enabled": false, "inbound_enabled": false }"#,
                CallScope::Both,
            ),
        ];
        for (json, scope) in cases {
            let settings = serde_json::from_str::<SettingsV1>(json)
                .unwrap()
                .into_settings();
            assert_eq!(settings.call_scope, scope, "{json}");
        }
    }

    #[test]
    fn speak_settings_round_trip_and_default_when_absent() {
        let settings = Settings {
            speak_output: SpeakOutput::File,
            speak_playback: SpeakPlayback::BySentence,
            speak_echo_guard: false,
            recording_folder: Some(PathBuf::from("D:\\Out")),
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert_eq!(json["speak_output"], "file");
        assert_eq!(json["speak_playback"], "by_sentence");
        let read = serde_json::from_value::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(read, settings);
        // A file written before the "speak" mode: its defaults, guard on.
        let read = serde_json::from_str::<SettingsV1>(r#"{ "version": 1 }"#)
            .unwrap()
            .into_settings();
        assert_eq!(read.speak_output, SpeakOutput::default());
        assert!(read.speak_echo_guard);
        assert_eq!(read.recording_folder, None);
    }

    #[test]
    fn window_settings_round_trip_and_default_when_absent() {
        let settings = Settings {
            favorite_languages: vec![
                LanguageCode::new("pt-BR").unwrap(),
                LanguageCode::new("fr").unwrap(),
            ],
            close_action: CloseAction::Quit,
            bubble_style: BubbleStyle::Compact,
            received_as: ReceivedAs::VoiceAndText,
            text_panel_open: true,
            subtitles: SubtitleBand {
                shown: true,
                pinned: false,
                own_words: true,
            },
            ..Settings::default()
        };
        let json = serde_json::to_value(SettingsV1::from(&settings)).unwrap();
        assert_eq!(
            json["favorite_languages"],
            serde_json::json!(["pt-BR", "fr"])
        );
        assert_eq!(json["close_action"], "quit");
        assert_eq!(json["bubble_style"], "compact");
        assert_eq!(json["received_as"], "voice_and_text");
        let back = serde_json::from_value::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(back, settings);
        // Written before they existed: no favourites, closing keeps running.
        let old = serde_json::from_str::<SettingsV1>(r#"{ "version": 1, "theme": "dark" }"#)
            .unwrap()
            .into_settings();
        assert!(old.favorite_languages.is_empty());
        assert!(old.favorite_voices.is_empty());
        assert_eq!(old.close_action, CloseAction::Tray);
        assert_eq!(old.bubble_style, BubbleStyle::Full);
        assert_eq!(old.received_as, ReceivedAs::Voice);
        assert!(!old.text_panel_open);
        assert_eq!(old.subtitles, SubtitleBand::default());
        assert_eq!(old.theme, Theme::Dark, "the rest is kept");
    }

    #[test]
    fn favorites_and_close_action_are_read_leniently() {
        let json = r#"{
            "version": 1,
            "favorite_languages": ["fr", "pt BR", "en", "FR", "<b>"],
            "favorite_voices": ["zoe", " ", "bob", "zoe"],
            "close_action": "minimise",
            "bubble_style": "tiny",
            "received_as": "smell"
        }"#;
        let settings = serde_json::from_str::<SettingsV1>(json)
            .unwrap()
            .into_settings();
        assert_eq!(
            settings.favorite_languages,
            vec![
                LanguageCode::new("fr").unwrap(),
                LanguageCode::new("en").unwrap()
            ]
        );
        assert_eq!(
            settings.favorite_voices,
            vec![
                VoiceName::new("zoe").unwrap(),
                VoiceName::new("bob").unwrap()
            ]
        );
        assert_eq!(settings.close_action, CloseAction::Tray);
        assert_eq!(settings.bubble_style, BubbleStyle::Full);
        assert_eq!(settings.received_as, ReceivedAs::Voice);
    }

    #[test]
    fn empty_object_is_the_default() {
        let settings = serde_json::from_str::<SettingsV1>("{}")
            .unwrap()
            .into_settings();
        assert_eq!(settings, Settings::default());
    }
}
