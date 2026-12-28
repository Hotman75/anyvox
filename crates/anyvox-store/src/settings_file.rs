//! Settings saved as a versioned JSON file in the data folder.

use std::path::PathBuf;
use std::sync::Mutex;

use anyvox_core::config::settings::Settings;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::settings_store::SettingsStore;

use crate::json_file;
use crate::paths::DataDir;
use crate::settings_schema::{SCHEMA_VERSION, SettingsV1, VersionHeader};

/// [`SettingsStore`] backed by `settings.json`.
///
/// A file written by a newer Anyvox (higher version) is never overwritten by
/// a load: [`load`](SettingsStore::load) fails with
/// [`ErrorCode::SettingsUnavailable`] and leaves it untouched.
#[derive(Debug)]
pub struct JsonSettingsStore {
    path: PathBuf,
    /// Serialises saves from several threads.
    write_lock: Mutex<()>,
}

impl JsonSettingsStore {
    /// Store using the settings file of `dir`.
    pub fn new(dir: &DataDir) -> Self {
        Self {
            path: dir.settings_path(),
            write_lock: Mutex::new(()),
        }
    }
}

impl SettingsStore for JsonSettingsStore {
    fn load(&self) -> Result<Option<Settings>, ErrorCode> {
        let unavailable = |_| ErrorCode::SettingsUnavailable;
        let Some(raw) = json_file::read::<serde_json::Value>(&self.path).map_err(unavailable)?
        else {
            return Ok(None);
        };
        let header: VersionHeader =
            serde_json::from_value(raw.clone()).map_err(|_| ErrorCode::SettingsUnavailable)?;
        match header.version {
            Some(SCHEMA_VERSION) => {
                let file: SettingsV1 =
                    serde_json::from_value(raw).map_err(|_| ErrorCode::SettingsUnavailable)?;
                Ok(Some(file.into_settings()))
            }
            // No earlier version exists yet; a later one is not understood.
            _ => Err(ErrorCode::SettingsUnavailable),
        }
    }

    fn save(&self, settings: &Settings) -> Result<(), ErrorCode> {
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| ErrorCode::SettingsUnavailable)?;
        json_file::write_atomic(&self.path, &SettingsV1::from(settings))
            .map_err(|_| ErrorCode::SettingsUnavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyvox_core::config::bubble_style::BubbleStyle;
    use anyvox_core::config::call_scope::CallScope;
    use anyvox_core::config::close_action::CloseAction;
    use anyvox_core::config::currency::CurrencyCode;
    use anyvox_core::config::key_slot::KeySlot;
    use anyvox_core::config::languages::{LanguageCode, LanguagePair};
    use anyvox_core::config::received_as::ReceivedAs;
    use anyvox_core::config::shortcut::Shortcut;
    use anyvox_core::config::speak::{SpeakOutput, SpeakPlayback};
    use anyvox_core::config::start_mode::StartMode;
    use anyvox_core::config::subtitles::SubtitleBand;
    use anyvox_core::config::theme::Theme;
    use anyvox_core::config::voices::{VoiceChoice, VoiceName};
    use anyvox_core::config::volume::Volume;
    use anyvox_core::metrics::cost::UsdMicros;
    use anyvox_core::ports::app_audio::AppId;
    use anyvox_core::ports::devices::DeviceId;
    use std::path::PathBuf;

    fn scratch(name: &str) -> DataDir {
        let root = std::env::temp_dir().join(format!(
            "anyvox-store-settings-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        DataDir::at(root)
    }

    fn lang(code: &str) -> LanguageCode {
        LanguageCode::new(code).unwrap()
    }

    fn customised() -> Settings {
        Settings {
            version: Settings::CURRENT_VERSION,
            languages: Some(LanguagePair {
                mine: lang("fr"),
                theirs: lang("pt-BR"),
            }),
            voice_outbound: VoiceChoice::Prebuilt(VoiceName::new("Kore").unwrap()),
            voice_inbound: VoiceChoice::Prebuilt(VoiceName::new("Puck").unwrap()),
            daily_cap: Some(UsdMicros(500_000)),
            stop_at_cap: false,
            notify_spending: false,
            check_updates: false,
            start_mode: StartMode::Listen,
            toggle_shortcut: None,
            pause_shortcut: Shortcut::new("Ctrl+Alt+P"),
            typed_shortcut: Shortcut::new("Ctrl+F7"),
            typed_pinned: false,
            call_scope: CallScope::Other,
            microphone: Some(DeviceId::new("{0.0.1.00000000}.{mic}")),
            headphones: Some(DeviceId::new("{0.0.0.00000000}.{hp}")),
            call_app: Some(AppId::new("C:\\Apps\\call.exe")),
            monthly_cap: Some(UsdMicros(10_000_000)),
            currency: CurrencyCode::new("EUR"),
            ui_language: Some(lang("fr")),
            recent_languages: vec![lang("pt-BR"), lang("en")],
            pill_visible: false,
            speaker_mode: true,
            translation_volume: Volume::from_percent(70),
            hear_own_translation: true,
            theme: Theme::Dark,
            onboarding_done: true,
            consent_accepted: true,
            active_key: KeySlot::Paid,
            listen_app: Some(AppId::new("C:\\Apps\\player.exe")),
            original_volume: Volume::from_percent(40),
            speak_output: SpeakOutput::Device(Some(DeviceId::new("{0.0.0.00000000}.{spk}"))),
            speak_playback: SpeakPlayback::BySentence,
            speak_echo_guard: false,
            recording_folder: Some(PathBuf::from("C:\\Recordings")),
            favorite_languages: vec![lang("en"), lang("pt-BR")],
            favorite_voices: vec![
                VoiceName::new("Puck").unwrap(),
                VoiceName::new("Kore").unwrap(),
            ],
            close_action: CloseAction::Quit,
            bubble_style: BubbleStyle::Compact,
            received_as: ReceivedAs::Text,
            text_panel_open: true,
            subtitles: SubtitleBand {
                shown: true,
                pinned: false,
                own_words: true,
            },
        }
    }

    #[test]
    fn first_run_has_no_settings() {
        let dir = scratch("first-run");
        assert_eq!(JsonSettingsStore::new(&dir).load(), Ok(None));
    }

    #[test]
    fn round_trips_every_field() {
        let dir = scratch("round-trip");
        let store = JsonSettingsStore::new(&dir);
        for settings in [Settings::default(), customised()] {
            store.save(&settings).unwrap();
            assert_eq!(store.load().unwrap(), Some(settings));
        }
        // A new store instance (next launch) reads the same file.
        assert_eq!(
            JsonSettingsStore::new(&dir).load().unwrap(),
            Some(customised())
        );
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    /// Files written while the people heard could be told apart, and the
    /// voice heard could be chosen the first time: all of them are
    /// forgotten, the voice heard starts again from the one reproduced.
    #[test]
    fn the_former_voices_heard_are_forgotten() {
        let dir = scratch("former-voices-heard");
        std::fs::create_dir_all(dir.root()).unwrap();
        let former = r#"{ "version": 1, "separate_voices": true,
            "voice_second": { "kind": "prebuilt", "name": "Zephyr" },
            "voice_per_person": true,
            "people_voices": [null, { "kind": "reproduced" }, null, null],
            "voice_inbound": { "kind": "prebuilt", "name": "Puck" },
            "voice_outbound": { "kind": "prebuilt", "name": "Kore" },
            "theme": "dark" }"#;
        std::fs::write(dir.settings_path(), former).unwrap();
        let store = JsonSettingsStore::new(&dir);
        let read = store.load().unwrap().unwrap();
        assert_eq!(read.theme, Theme::Dark, "the rest is kept");
        let kore = VoiceChoice::Prebuilt(VoiceName::new("Kore").unwrap());
        assert_eq!(read.voice_outbound, kore);
        assert_eq!(read.voice_inbound, VoiceChoice::Reproduced);
        store.save(&read).unwrap();
        let written = std::fs::read_to_string(dir.settings_path()).unwrap();
        for former in [
            "separate_voices",
            "voice_second",
            "voice_per_person",
            "people_voices",
            "voice_inbound",
        ] {
            assert!(!written.contains(former), "{former}");
        }
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn newer_version_is_refused_and_kept() {
        let dir = scratch("newer");
        std::fs::create_dir_all(dir.root()).unwrap();
        let newer = r#"{ "version": 99, "call_scope": "mine" }"#;
        std::fs::write(dir.settings_path(), newer).unwrap();
        let store = JsonSettingsStore::new(&dir);
        assert_eq!(store.load(), Err(ErrorCode::SettingsUnavailable));
        assert_eq!(std::fs::read_to_string(dir.settings_path()).unwrap(), newer);
        std::fs::remove_dir_all(dir.root()).unwrap();
    }

    #[test]
    fn corrupt_or_unversioned_file_is_an_error() {
        let dir = scratch("corrupt");
        std::fs::create_dir_all(dir.root()).unwrap();
        let store = JsonSettingsStore::new(&dir);
        for content in ["{ oops", "{}", "[1, 2]"] {
            std::fs::write(dir.settings_path(), content).unwrap();
            assert_eq!(
                store.load(),
                Err(ErrorCode::SettingsUnavailable),
                "{content}"
            );
        }
        std::fs::remove_dir_all(dir.root()).unwrap();
    }
}
