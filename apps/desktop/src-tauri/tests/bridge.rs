//! J1-17: the shell's bridge, without any window. Commands go through the
//! same functions the Tauri commands call; events and level frames come out
//! of the bridge thread into a recording sink. The engine runs on the
//! testkit's devices and the real Gemini client talks to the local fake.

mod support;

use std::time::Duration;

use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioInfo, AppId};
use anyvox_desktop::bridge::levels::MIN_LEVELS_INTERVAL;
use anyvox_desktop::commands::recording::{self as recording_cmd, FolderTarget};
use anyvox_desktop::commands::{
    api_key, app_icon, devices, engine, listen, mode, settings, speak, window,
};
use anyvox_desktop::dto::api_keys::KeySlotDto;
use anyvox_desktop::dto::call_scope::CallScopeDto;
use anyvox_desktop::dto::event::EventDto;
use anyvox_desktop::dto::mode::ModeDto;
use anyvox_desktop::dto::recording::SaveRecordingDto;
use anyvox_desktop::dto::settings::LanguagePairDto;
use anyvox_desktop::dto::speak::{SpeakOutputDto, SpeakPlaybackDto};
use anyvox_desktop::dto::state::DirectionDto;
use anyvox_desktop::error::ShellError;
use anyvox_desktop::recording::save;
use anyvox_fake_gemini::Scenario;
use anyvox_recording::RecordingStamp;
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

    api_key::set_api_key(&rig.shell, KeySlotDto::Free, format!("  {KEY}\n")).expect("key accepted");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ApiKeyPresenceChanged(true)
    })));
    assert!(wait_for(WAIT, || api_key::has_api_key(&rig.shell)));

    let snapshot = serde_json::to_string(&engine::get_snapshot(&rig.shell)).unwrap();
    let events = serde_json::to_string(&rig.sink.events()).unwrap();
    assert!(snapshot.contains("\"apiKeyPresent\":true"));
    assert!(!snapshot.contains(KEY) && !events.contains(KEY));

    api_key::clear_api_key(&rig.shell, KeySlotDto::Free).expect("cleared");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ApiKeyPresenceChanged(false)
    })));
}

/// Malformed keys are refused before reaching the engine, with codes only.
#[test]
fn malformed_keys_are_refused_with_codes() {
    let rig = Rig::start(Key::Missing);
    let blank = api_key::set_api_key(&rig.shell, KeySlotDto::Free, " \n".to_owned());
    assert_eq!(blank, Err(ShellError::Engine(ErrorCode::ApiKeyMissing)));
    let control = api_key::set_api_key(&rig.shell, KeySlotDto::Free, "bad\nkey".to_owned());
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

/// The user's words and their translation reach the text panel as one line
/// that grows, kept for a window opened later, and forgotten when
/// translation starts again.
#[test]
fn the_text_reaches_the_panel() {
    let rig = Rig::start_with_scenario(Scenario::transcribed());
    let speech = rig.speak();
    engine::set_translation_enabled(&rig.shell, true).expect("sent");
    assert!(
        wait_for(WAIT * 2, || rig.sink.texts().iter().any(|line| {
            line.direction == DirectionDto::Outbound
                && line.translated.contains("translated2")
                && line.spoken.contains("spoken2")
        })),
        "no line with both texts"
    );
    let first = rig.sink.texts()[0].id;
    assert_eq!(rig.text.lines()[0].id, first);

    drop(speech);
    engine::set_translation_enabled(&rig.shell, false).expect("sent");
    assert!(wait_for(WAIT, || !engine::get_snapshot(&rig.shell)
        .translation_enabled));
    assert!(!rig.text.lines().is_empty(), "still readable once stopped");
    engine::set_translation_enabled(&rig.shell, true).expect("sent");
    assert!(wait_for(WAIT, || rig.text.lines().is_empty()));
}

/// Pausing: ignored while translation is off; once on, the window sees the
/// pause and the resume, in the events and the snapshot, and stopping ends
/// the pause.
#[test]
fn the_pause_reaches_the_window() {
    let rig = Rig::start(Key::Stored);
    engine::toggle_translation_paused(&rig.shell).expect("sent");
    engine::set_translation_enabled(&rig.shell, true).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::TranslationEnabledChanged(true)
    })));
    assert!(!has_event(&rig, |e| matches!(
        e,
        EventDto::TranslationPausedChanged(_)
    )));

    engine::set_translation_paused(&rig.shell, true).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::TranslationPausedChanged(true)
    })));
    assert!(engine::get_snapshot(&rig.shell).translation_paused);

    engine::toggle_translation_paused(&rig.shell).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::TranslationPausedChanged(false)
    })));
    assert!(!engine::get_snapshot(&rig.shell).translation_paused);

    engine::set_translation_paused(&rig.shell, true).expect("sent");
    engine::set_translation_enabled(&rig.shell, false).expect("sent");
    assert!(wait_for(WAIT, || {
        let snapshot = engine::get_snapshot(&rig.shell);
        !snapshot.translation_enabled && !snapshot.translation_paused
    }));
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
    engine::set_call_scope(&rig.shell, CallScopeDto::Mine).expect("sent");
    assert!(wait_for(WAIT, || engine::get_snapshot(&rig.shell)
        .settings
        .call_scope
        == CallScopeDto::Mine));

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

/// J2-10: the "listen" commands refuse an empty application identifier
/// and a "volume of the original" outside 5 to 100 %, and accept the ends
/// of that range.
#[test]
fn listen_commands_refuse_malformed_values() {
    let rig = Rig::start(Key::Stored);
    for empty in ["", " "] {
        assert_eq!(
            listen::select_listen_app(&rig.shell, Some(empty.to_owned())),
            Err(ShellError::InvalidArgument)
        );
    }
    for outside in [0, 4, 101, u8::MAX] {
        assert_eq!(
            listen::set_original_volume(&rig.shell, outside),
            Err(ShellError::InvalidArgument)
        );
    }
    for inside in [5, 100] {
        assert_eq!(listen::set_original_volume(&rig.shell, inside), Ok(()));
    }
    assert_eq!(listen::select_listen_app(&rig.shell, None), Ok(()));
}

/// J2-6: the applications playing sound reach the window with a
/// `devicesChanged` event, and the call audio commands (call application,
/// headphones, translation volume, speaker mode) reach the engine.
#[test]
fn call_audio_commands_reach_the_engine() {
    let rig = Rig::start(Key::Stored);
    rig.devices.set_apps(vec![AppAudioInfo {
        id: AppId::new("app-1"),
        display_name: "Call".to_owned(),
        is_browser: false,
    }]);
    assert!(wait_for(WAIT, || has_event(&rig, |e| matches!(
        e,
        EventDto::DevicesChanged
    ))));
    assert!(wait_for(WAIT, || engine::get_snapshot(&rig.shell)
        .devices
        .apps
        .iter()
        .any(|a| a.id == "app-1")));
    // Only an application the engine offers has its icon read.
    assert!(app_icon::is_offered(&rig.shell, "app-1"));
    assert!(!app_icon::is_offered(&rig.shell, r"c:\other.exe"));

    devices::select_call_app(&rig.shell, Some("app-1".to_owned())).expect("sent");
    devices::select_headphones(&rig.shell, Some("headphones".to_owned())).expect("sent");
    settings::set_translation_volume(&rig.shell, 40).expect("sent");
    settings::set_speaker_mode(&rig.shell, true).expect("sent");
    assert!(wait_for(WAIT, || {
        let s = engine::get_snapshot(&rig.shell).settings;
        s.call_app.as_deref() == Some("app-1")
            && s.headphones.as_deref() == Some("headphones")
            && s.translation_volume == 40
            && s.speaker_mode
    }));

    devices::select_call_app(&rig.shell, None).expect("sent");
    assert!(wait_for(WAIT, || engine::get_snapshot(&rig.shell)
        .settings
        .call_app
        .is_none()));
    assert_eq!(
        devices::select_call_app(&rig.shell, Some(" ".to_owned())),
        Err(ShellError::InvalidArgument)
    );
}

/// The mode command reaches the engine; the window learns the mode and
/// the "try my voice" state, as names, and switching back stops it.
#[test]
fn try_voice_mode_is_reported() {
    let rig = Rig::start(Key::Stored);
    mode::set_mode(&rig.shell, ModeDto::TryVoice).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ModeChanged(ModeDto::TryVoice)
    })));
    assert!(wait_for(WAIT, || {
        let snapshot = engine::get_snapshot(&rig.shell);
        snapshot.mode == ModeDto::TryVoice && snapshot.sentence.phase == "listening"
    }));
    mode::set_mode(&rig.shell, ModeDto::Call).expect("sent");
    assert!(wait_for(WAIT, || {
        engine::get_snapshot(&rig.shell).sentence.phase == "idle"
    }));
    assert!(has_event(
        &rig,
        |e| matches!(e, EventDto::TryVoiceChanged(s) if s.phase == "listening")
    ));
}

/// Closing the window that started "try my voice" leaves it, even when the
/// switch was asked and not confirmed yet; closing it in the call mode, or
/// closing another window, changes nothing.
#[test]
fn closing_the_window_that_started_try_voice_leaves_it() {
    let rig = Rig::start(Key::Stored);
    mode::window_closed(&rig.shell, "other").expect("sent");
    std::thread::sleep(Duration::from_millis(200));
    assert!(!has_event(&rig, |e| matches!(e, EventDto::ModeChanged(_))));

    mode::set_mode_from(&rig.shell, "other", ModeDto::TryVoice).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ModeChanged(ModeDto::TryVoice)
    })));
    // The main window did not start it: closing it keeps it going.
    mode::window_closed(&rig.shell, "main").expect("sent");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(engine::get_snapshot(&rig.shell).mode, ModeDto::TryVoice);

    mode::window_closed(&rig.shell, "other").expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ModeChanged(ModeDto::Call)
    })));
    let snapshot = engine::get_snapshot(&rig.shell);
    assert_eq!(snapshot.mode, ModeDto::Call);
    assert_eq!(snapshot.sentence.phase, "idle");
}

/// Leaving a window's "try my voice" only ends a "try my voice"
/// that window started: merely visiting it while translating in another
/// mode, or after another window took the engine elsewhere, cuts nothing.
#[test]
fn leaving_try_voice_ends_only_the_one_that_window_started() {
    let rig = Rig::start(Key::Stored);
    mode::set_mode_from(&rig.shell, "main", ModeDto::Listen).expect("sent");
    assert!(wait_for(WAIT, || {
        engine::get_snapshot(&rig.shell).mode == ModeDto::Listen
    }));
    mode::try_voice_left(&rig.shell, "other").expect("sent");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(engine::get_snapshot(&rig.shell).mode, ModeDto::Listen);

    mode::set_mode_from(&rig.shell, "other", ModeDto::TryVoice).expect("sent");
    mode::set_mode_from(&rig.shell, "main", ModeDto::Listen).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::ModeChanged(ModeDto::TryVoice)
    })));
    assert!(wait_for(WAIT, || {
        engine::get_snapshot(&rig.shell).mode == ModeDto::Listen
    }));
    // The main window took the engine elsewhere: leaving the section keeps it.
    mode::try_voice_left(&rig.shell, "other").expect("sent");
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(engine::get_snapshot(&rig.shell).mode, ModeDto::Listen);

    mode::set_mode_from(&rig.shell, "other", ModeDto::TryVoice).expect("sent");
    assert!(wait_for(WAIT, || {
        engine::get_snapshot(&rig.shell).mode == ModeDto::TryVoice
    }));
    mode::try_voice_left(&rig.shell, "other").expect("sent");
    assert!(wait_for(WAIT, || {
        engine::get_snapshot(&rig.shell).mode == ModeDto::Call
    }));
}

/// No level frame nor sound trace without a subscribed window; about 30
/// frames and 20 traces per second with one; none again once the last
/// window is gone (destroyed).
#[test]
fn levels_flow_only_while_a_window_listens() {
    let rig = Rig::start(Key::Stored);
    let _speech = rig.speak();
    std::thread::sleep(Duration::from_millis(300));
    assert!(rig.sink.level_times().is_empty(), "levels without a window");
    assert!(rig.sink.envelopes().is_empty(), "traces without a window");

    window::set_levels_subscribed(&rig.shell, "main", true).expect("subscribed");
    window::set_levels_subscribed(&rig.shell, "pill", true).expect("subscribed");
    // However busy the machine: enough of both end up coming.
    assert!(
        wait_for(WAIT, || rig.sink.level_times().len() >= 15
            && rig.sink.envelopes().len() >= 5),
        "too few frames or traces"
    );
    let times = rig.sink.level_times();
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
    assert_eq!(
        rig.shell.levels().windows(),
        ["pill"],
        "frames go to the pill only"
    );
    rig.sink.clear_levels();
    assert!(
        wait_for(WAIT, || !rig.sink.level_times().is_empty()),
        "the pill lost its levels"
    );

    // Last window destroyed: frames stop.
    window::set_levels_subscribed(&rig.shell, "pill", false).expect("unsubscribed");
    assert!(rig.shell.levels().windows().is_empty());
    std::thread::sleep(Duration::from_millis(100));
    rig.sink.clear_levels();
    std::thread::sleep(Duration::from_millis(400));
    assert!(
        rig.sink.level_times().is_empty(),
        "levels after the last window"
    );
    assert!(
        rig.sink.envelopes().is_empty(),
        "traces after the last window"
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

const STAMP: RecordingStamp = RecordingStamp {
    day: 13,
    month: 12,
    hour: 14,
    minute: 5,
};

/// Lot 3: the "speak" settings reach the engine and come back in the
/// snapshot; an empty device identifier is refused.
#[test]
fn speak_commands_reach_the_engine() {
    let rig = Rig::start(Key::Stored);
    speak::set_speak_output(&rig.shell, SpeakOutputDto::File).expect("sent");
    speak::set_speak_playback(&rig.shell, SpeakPlaybackDto::BySentence).expect("sent");
    speak::set_speak_echo_guard(&rig.shell, false).expect("sent");
    assert!(wait_for(WAIT, || {
        let s = engine::get_snapshot(&rig.shell).settings;
        s.speak_output == SpeakOutputDto::File
            && s.speak_playback == SpeakPlaybackDto::BySentence
            && !s.speak_echo_guard
    }));
    let device = SpeakOutputDto::Device {
        device_id: Some("headphones".to_owned()),
    };
    speak::set_speak_output(&rig.shell, device.clone()).expect("sent");
    assert!(wait_for(WAIT, || engine::get_snapshot(&rig.shell)
        .settings
        .speak_output
        == device));
    assert_eq!(
        speak::set_speak_output(
            &rig.shell,
            SpeakOutputDto::Device {
                device_id: Some(" ".to_owned())
            }
        ),
        Err(ShellError::InvalidArgument)
    );
}

/// Lot 3: with nothing recorded, saving fails with a code before any
/// dialog, and there is no folder to open.
#[test]
fn saving_without_a_recording_opens_no_dialog() {
    let rig = Rig::start(Key::Stored);
    let mut asked = false;
    let saved = save::save_recording(&rig.shell, None, STAMP, |_| {
        asked = true;
        None
    });
    assert_eq!(
        saved.map_err(ShellError::code),
        Err("recording_unavailable")
    );
    assert!(!asked);
    assert_eq!(
        recording_cmd::folder_target(&rig.shell),
        Err(ShellError::FolderUnavailable)
    );
    // A second save while one runs is refused.
    let _busy = rig.shell.recordings().begin().expect("free");
    assert_eq!(
        save::save_recording(&rig.shell, None, STAMP, |_| None),
        Err(ShellError::RecordingBusy)
    );
}

/// Lot 3: a "speak" recording to a file, stopped, then saved: cancelling
/// keeps it, saving writes the WAV, remembers the folder (only its name
/// reaches the window), releases the recording and points "open the
/// folder" at the file. No path ever reaches the window.
#[test]
fn a_speak_recording_is_saved_then_released() {
    let rig = Rig::start(Key::Stored);
    let folder = std::env::temp_dir().join(format!("anyvox-bridge-rec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("temporary folder");

    speak::set_speak_output(&rig.shell, SpeakOutputDto::File).expect("sent");
    mode::set_mode(&rig.shell, ModeDto::Speak).expect("sent");
    let _speech = rig.speak();
    engine::set_translation_enabled(&rig.shell, true).expect("sent");
    assert!(
        wait_for(Duration::from_secs(15), || {
            let s = engine::get_snapshot(&rig.shell);
            s.recording.state == "recording" && s.recording.duration_ms >= 1_000
        }),
        "recording: {:?}",
        engine::get_snapshot(&rig.shell).recording
    );
    engine::set_translation_enabled(&rig.shell, false).expect("sent");
    assert!(wait_for(WAIT, || engine::get_snapshot(&rig.shell)
        .recording
        .state
        == "ready"));

    let cancelled = save::save_recording(&rig.shell, Some(folder.clone()), STAMP, |proposal| {
        assert_eq!(proposal.folder.as_deref(), Some(folder.as_path()));
        assert_eq!(proposal.file_name, "Anyvox 13-12 14h05.wav");
        // While the dialog is open: every window sees the save, and the
        // recording cannot be deleted under it.
        assert!(wait_for(WAIT, || engine::get_snapshot(&rig.shell)
            .recording
            .saving));
        assert_eq!(
            recording_cmd::discard_recording(&rig.shell),
            Err(ShellError::RecordingBusy)
        );
        None
    });
    assert_eq!(cancelled, Ok(SaveRecordingDto::Cancelled));
    assert!(wait_for(WAIT, || !engine::get_snapshot(&rig.shell)
        .recording
        .saving));
    assert_eq!(engine::get_snapshot(&rig.shell).recording.state, "ready");
    assert!(
        rig.sink
            .events()
            .iter()
            .any(|e| matches!(e, EventDto::RecordingChanged(r) if r.state == "ready")),
        "the recording's changes are events"
    );

    // Starting again would record over it: refused until it is deleted.
    engine::set_translation_enabled(&rig.shell, true).expect("sent");
    assert!(wait_for(WAIT, || rig.sink.events().iter().any(
        |e| matches!(e, EventDto::Error { code, .. } if *code == "recording_pending")
    )));
    assert!(!engine::get_snapshot(&rig.shell).translation_enabled);

    let target = folder.join("talk");
    let saved = save::save_recording(&rig.shell, None, STAMP, |_| Some(target.clone()));
    assert_eq!(
        saved,
        Ok(SaveRecordingDto::Saved {
            file_name: "talk.wav".to_owned()
        })
    );
    let file = folder.join("talk.wav");
    let bytes = std::fs::read(&file).expect("written");
    assert!(bytes.starts_with(b"RIFF") && bytes.len() > 44);

    let folder_name = folder.file_name().unwrap().to_string_lossy().into_owned();
    assert!(wait_for(WAIT, || {
        let s = engine::get_snapshot(&rig.shell);
        s.recording.state == "empty"
            && s.settings.recording_folder.as_deref() == Some(folder_name.as_str())
    }));
    assert_eq!(
        recording_cmd::folder_target(&rig.shell),
        Ok(FolderTarget::File(file.clone()))
    );
    let parent = folder.parent().unwrap().to_string_lossy().into_owned();
    let seen = format!(
        "{:?} {:?}",
        rig.sink.events(),
        serde_json::to_string(&engine::get_snapshot(&rig.shell)).unwrap()
    );
    assert!(!seen.contains(&parent), "a path reached the window");

    recording_cmd::discard_recording(&rig.shell).expect("sent");
    std::fs::remove_dir_all(&folder).expect("cleaned");
}

/// Installing an update closes the application: nothing it would cut can
/// start meanwhile, whoever asks (windows, tray, shortcut).
#[test]
fn nothing_starts_while_an_update_is_being_installed() {
    let rig = Rig::start(Key::Stored);
    rig.shell.set_installing(true);
    for refused in [
        engine::set_translation_enabled(&rig.shell, true),
        engine::toggle_translation(&rig.shell),
        mode::set_mode(&rig.shell, ModeDto::TryVoice),
    ] {
        assert_eq!(refused.map_err(ShellError::code), Err("update_busy"));
    }
    engine::set_translation_enabled(&rig.shell, false).expect("stopping is allowed");

    // The installation failed: everything works again.
    rig.shell.set_installing(false);
    engine::set_translation_enabled(&rig.shell, true).expect("sent");
    assert!(wait_for(WAIT, || has_event(&rig, |e| {
        *e == EventDto::TranslationEnabledChanged(true)
    })));
}
