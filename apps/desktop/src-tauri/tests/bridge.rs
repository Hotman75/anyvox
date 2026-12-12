//! J1-17: the shell's bridge, without any window. Commands go through the
//! same functions the Tauri commands call; events and level frames come out
//! of the bridge thread into a recording sink. The engine runs on the
//! testkit's devices and the real Gemini client talks to the local fake.

mod support;

use std::time::Duration;

use anyvox_core::error::ErrorCode;
use anyvox_desktop::bridge::levels::MIN_LEVELS_INTERVAL;
use anyvox_desktop::commands::{api_key, devices, engine, settings, window};
use anyvox_desktop::dto::event::EventDto;
use anyvox_desktop::dto::settings::LanguagePairDto;
use anyvox_desktop::dto::state::DirectionDto;
use anyvox_desktop::error::ShellError;
use support::{KEY, Key, Rig, wait_for};

const WAIT: Duration = Duration::from_secs(5);

fn has_event(rig: &Rig, wanted: impl Fn(&EventDto) -> bool) -> bool {
    rig.sink.events().iter().any(wanted)
}

/// The key goes in through the command, the window learns only that it is
/// stored: neither the snapshot nor any event carries it.
#[test]
fn the_api_key_never_comes_back() {
    let rig = Rig::start(Key::Missing);
    assert!(!engine::get_snapshot(&rig.shell).api_key_present);
    assert!(!api_key::has_api_key(&rig.shell));

    api_key::set_api_key(&rig.shell, format!("  {KEY}\n")).expect("key accepted");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ApiKeyPresenceChanged(true)
    })));
    assert!(wait_for(WAIT, || api_key::has_api_key(&rig.shell)));

    let snapshot = serde_json::to_string(&engine::get_snapshot(&rig.shell)).unwrap();
    let events = serde_json::to_string(&rig.sink.events()).unwrap();
    assert!(snapshot.contains("\"apiKeyPresent\":true"));
    assert!(!snapshot.contains(KEY) && !events.contains(KEY));

    api_key::clear_api_key(&rig.shell).expect("cleared");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ApiKeyPresenceChanged(false)
    })));
}

/// Malformed keys are refused before reaching the engine, with codes only.
#[test]
fn malformed_keys_are_refused_with_codes() {
    let rig = Rig::start(Key::Missing);
    let blank = api_key::set_api_key(&rig.shell, " \n".to_owned());
    assert_eq!(blank, Err(ShellError::Engine(ErrorCode::ApiKeyMissing)));
    let control = api_key::set_api_key(&rig.shell, "bad\nkey".to_owned());
    assert_eq!(control.map_err(ShellError::code), Err("api_key_rejected"));
}

/// Switching translation on through the command: the window sees the
/// switch and the session states, and speech reaches the fake server.
#[test]
fn translation_runs_through_the_fake_gemini() {
    let rig = Rig::start(Key::Stored);
    let _speech = rig.speak();
    engine::set_translation_enabled(&rig.shell, true).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::TranslationEnabledChanged(true)
    })));
    assert!(
        wait_for(WAIT, || has_event(&rig, |e| matches!(
            e,
            EventDto::StateChanged { direction: DirectionDto::Outbound, state }
                if state.name == "streaming"
        ))),
        "events: {:?}",
        rig.sink.events()
    );
    assert!(rig.connections() >= 1);
    assert!(engine::get_snapshot(&rig.shell).translation_enabled);
}

/// Settings and device commands reach the engine; malformed values are
/// refused with `invalid_argument`.
#[test]
fn commands_reach_the_engine() {
    let rig = Rig::start(Key::Stored);
    let pair = LanguagePairDto {
        mine: "de".to_owned(),
        theirs: "en".to_owned(),
    };
    settings::set_languages(&rig.shell, pair.clone()).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| matches!(
        e,
        EventDto::SettingsChanged(s) if s.languages.as_ref() == Some(&pair)
    ))));
    engine::set_direction_enabled(&rig.shell, DirectionDto::Inbound, false).expect("sent");
    assert!(wait_for(WAIT, || !engine::get_snapshot(&rig.shell)
        .settings
        .inbound_enabled));

    assert_eq!(
        settings::set_translation_volume(&rig.shell, 101),
        Err(ShellError::InvalidArgument)
    );
    assert_eq!(
        devices::select_microphone(&rig.shell, Some(String::new())),
        Err(ShellError::InvalidArgument)
    );
    let bad_pair = LanguagePairDto {
        mine: "fr".to_owned(),
        theirs: String::new(),
    };
    assert_eq!(
        settings::set_languages(&rig.shell, bad_pair),
        Err(ShellError::InvalidArgument)
    );
}

/// No level frame without a subscribed window; about 30 per second with
/// one; none again once the last window is gone (destroyed).
#[test]
fn levels_flow_only_while_a_window_listens() {
    let rig = Rig::start(Key::Stored);
    let _speech = rig.speak();
    std::thread::sleep(Duration::from_millis(300));
    assert!(rig.sink.level_times().is_empty(), "levels without a window");

    window::set_levels_subscribed(&rig.shell, "main", true).expect("subscribed");
    window::set_levels_subscribed(&rig.shell, "pill", true).expect("subscribed");
    std::thread::sleep(Duration::from_secs(1));
    let times = rig.sink.level_times();
    assert!(
        (15..=34).contains(&times.len()),
        "{} frames in one second",
        times.len()
    );
    let shortest = times
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .min()
        .expect("several frames");
    assert!(
        shortest >= MIN_LEVELS_INTERVAL - Duration::from_millis(2),
        "{shortest:?} between two frames"
    );

    // One window left: frames keep coming.
    window::set_levels_subscribed(&rig.shell, "main", false).expect("unsubscribed");
    rig.sink.clear_levels();
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !rig.sink.level_times().is_empty(),
        "the pill lost its levels"
    );

    // Last window destroyed: frames stop.
    window::set_levels_subscribed(&rig.shell, "pill", false).expect("unsubscribed");
    std::thread::sleep(Duration::from_millis(100));
    rig.sink.clear_levels();
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        rig.sink.level_times().is_empty(),
        "levels after the last window"
    );
}

/// The bridge ends with the engine, and commands then fail with a code.
#[test]
fn the_bridge_stops_with_the_engine() {
    let mut rig = Rig::start(Key::Stored);
    let took = rig.stop_engine();
    assert!(took < Duration::from_secs(2), "stopped in {took:?}");
    assert_eq!(
        engine::toggle_translation(&rig.shell),
        Err(ShellError::EngineStopped)
    );
    assert_eq!(
        window::set_levels_subscribed(&rig.shell, "main", true),
        Err(ShellError::EngineStopped)
    );
}
