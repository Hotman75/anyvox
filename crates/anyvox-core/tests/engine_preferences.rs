//! Preferences applied by the engine: mode at start-up, the voice the other
//! side hears and the one the user hears, spending options and shortcut
//! saved as given.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::config::bubble_style::BubbleStyle;
use anyvox_core::config::mode::Mode;
use anyvox_core::config::settings::Settings;
use anyvox_core::config::shortcut::Shortcut;
use anyvox_core::config::start_mode::StartMode;
use anyvox_core::config::voices::{VoiceChoice, VoiceName};
use anyvox_core::metrics::cost::UsdMicros;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::listen::{RATE, echo, listened_once, play};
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
fn the_chosen_voice_is_the_one_of_the_users_own_translation() {
    let voice = VoiceChoice::Prebuilt(VoiceName::new("Kore").expect("valid name"));
    let mut h = Harness::new();
    h.command(EngineCommand::SetVoice(voice.clone()));
    let settings = h.settings.saved().expect("saved");
    assert_eq!(settings.voice_outbound, voice);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&signals::speech_like(
        INTERNAL_SAMPLE_RATE,
        Duration::from_millis(500),
        5,
    ));
    assert_eq!(h.service.last().expect("open").config().voice, voice);
}

fn puck() -> VoiceChoice {
    VoiceChoice::Prebuilt(VoiceName::new("Puck").expect("valid name"))
}

#[test]
fn what_the_user_hears_keeps_the_reproduced_voice_by_default() {
    assert_eq!(Settings::default().voice_inbound, VoiceChoice::Reproduced);
    let (h, _) = listened_once();
    let session = h.service.last().expect("open");
    assert_eq!(session.config().target_language.as_str(), "fr");
    assert_eq!(session.config().voice, VoiceChoice::Reproduced);
}

#[test]
fn the_voice_heard_is_chosen_apart_from_the_users_own() {
    let mut h = Harness::listen(Policy::default());
    h.command(EngineCommand::SetInboundVoice(puck()));
    let settings = h.settings.saved().expect("saved");
    assert_eq!(settings.voice_inbound, puck());
    assert_eq!(settings.voice_outbound, VoiceChoice::Reproduced);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(
        &mut h,
        &mut echo,
        &signals::speech_like(RATE, Duration::from_secs(2), 3),
    );
    let session = h.service.last().expect("open");
    assert_eq!(session.config().target_language.as_str(), "fr");
    assert_eq!(session.config().voice, puck());
}

#[test]
fn the_voice_heard_changes_while_translating() {
    let (mut h, mut echo) = listened_once();
    h.command(EngineCommand::SetInboundVoice(puck()));
    play(
        &mut h,
        &mut echo,
        &signals::speech_like(RATE, Duration::from_secs(3), 5),
    );
    let session = h.service.last().expect("open");
    assert_eq!(session.config().voice, puck());
    // And back to the voice reproduced.
    h.command(EngineCommand::SetInboundVoice(VoiceChoice::Reproduced));
    play(
        &mut h,
        &mut echo,
        &signals::speech_like(RATE, Duration::from_secs(3), 7),
    );
    let session = h.service.last().expect("open");
    assert_eq!(session.config().voice, VoiceChoice::Reproduced);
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
