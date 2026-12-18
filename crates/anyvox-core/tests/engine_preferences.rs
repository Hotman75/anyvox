//! Preferences applied by the engine: mode at start-up, one voice per
//! direction, spending options and shortcut saved as given.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::bubble_style::BubbleStyle;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::mode::Mode;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::shortcut::Shortcut;
use anyvox_core::config::start_mode::StartMode;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::{Harness, settings_with_languages};

#[test]
fn the_engine_starts_in_the_chosen_mode() {
    for (start_mode, mode) in [
        (StartMode::Call, Mode::Call),
        (StartMode::Listen, Mode::Listen),
        (StartMode::Speak, Mode::Speak),
    ] {
        let saved = Settings {
            start_mode,
            ..settings_with_languages()
        };
        let h = Harness::with_settings(Policy::default(), saved);
        assert_eq!(h.snapshot().mode, mode);
        assert!(!h.snapshot().translation_enabled);
        // Same chains as when the mode is entered by hand.
        let mut by_hand = Harness::new();
        by_hand.command(EngineCommand::SetMode(mode));
        assert_eq!(h.snapshot().assembly, by_hand.snapshot().assembly);
    }
}

#[test]
fn each_direction_has_its_own_voice() {
    let voice = VoiceChoice::Prebuilt(VoiceName::new("Kore").expect("valid name"));
    let mut h = Harness::new();
    h.command(EngineCommand::SetVoice {
        direction: Direction::Outbound,
        voice: voice.clone(),
    });
    let settings = h.settings.saved().expect("saved");
    assert_eq!(settings.voice_outbound, voice);
    assert_eq!(settings.voice_inbound, VoiceChoice::default());
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::speech_like(
        INTERNAL_SAMPLE_RATE,
        Duration::from_millis(500),
        5,
    ));
    assert_eq!(h.service.last().expect("open").config().voice, voice);
}

#[test]
fn the_new_settings_are_saved() {
    let mut h = Harness::new();
    let shortcut = Shortcut::new("Ctrl+Shift+F9").expect("valid");
    h.command(EngineCommand::SetDailyCap(Some(UsdMicros(5))));
    h.command(EngineCommand::SetMonthlyCap(Some(UsdMicros(9))));
    h.command(EngineCommand::SetStopAtCap(false));
    h.command(EngineCommand::SetNotifySpending(false));
    h.command(EngineCommand::SetCheckUpdates(false));
    h.command(EngineCommand::SetStartMode(StartMode::Speak));
    h.command(EngineCommand::SetBubbleStyle(BubbleStyle::Compact));
    h.command(EngineCommand::SetToggleShortcut(Some(shortcut.clone())));
    let saved = h.settings.saved().expect("saved");
    assert_eq!(saved.daily_cap, Some(UsdMicros(5)));
    assert_eq!(saved.monthly_cap, Some(UsdMicros(9)));
    assert!(!saved.stop_at_cap && !saved.notify_spending);
    assert!(!saved.check_updates);
    assert_eq!(saved.start_mode, StartMode::Speak);
    assert_eq!(saved.bubble_style, BubbleStyle::Compact);
    assert_eq!(saved.toggle_shortcut, Some(shortcut));
    assert_eq!(h.snapshot().mode, Mode::Call, "only at the next start");

    h.command(EngineCommand::SetDailyCap(Some(UsdMicros::ZERO)));
    h.command(EngineCommand::SetMonthlyCap(Some(UsdMicros::ZERO)));
    h.command(EngineCommand::SetToggleShortcut(None));
    let saved = h.settings.saved().expect("saved");
    assert_eq!(
        (saved.daily_cap, saved.monthly_cap),
        (None, None),
        "zero means none"
    );
    assert_eq!(saved.toggle_shortcut, None);
}
