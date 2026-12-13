//! J3, lot 1b: the call translates the user's voice, the other side's, or
//! both. Switching while translating starts or stops only the chain
//! concerned; "the other side" alone needs neither the microphone nor the
//! virtual cable; the call application cannot change while translating.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::call_scope::CallScope;
use anyvox_core::config::settings::Settings;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::app_audio::{AppAudioInfo, AppId};
use anyvox_core::ports::devices::DeviceId;
use anyvox_core::ports::virtual_mic::VirtualMicStatus;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_session::FakeSessionControl;
use anyvox_testkit::fake_sink::Recording;
use anyvox_testkit::signals;
use engine_support::two_way::{CALL_APP, two_way_settings};
use engine_support::{CABLE, Harness, MIC};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// Both sides speak for `seconds`.
fn talk(h: &mut Harness, seconds: u64, seed: u64) {
    let speech = signals::speech_like(RATE, Duration::from_secs(seconds), seed);
    for block in speech.chunks(BLOCK_SAMPLES) {
        h.step_two_way(block, block);
    }
}

fn errors(h: &Harness, wanted: ErrorCode) -> usize {
    h.events
        .iter()
        .filter(|e| matches!(e, EngineEvent::Error { code, .. } if *code == wanted))
        .count()
}

/// Whether `session` receives no more audio while both sides keep
/// speaking (a stopped chain may keep its session warm a while).
fn stopped_sending(h: &mut Harness, session: &FakeSessionControl) -> bool {
    let before = session.sent_log().len();
    talk(h, 2, 7);
    session.sent_log().len() == before
}

/// Call harness on `scope`, without the virtual cable installed.
fn without_cable(scope: CallScope) -> Harness {
    let settings = Settings {
        call_scope: scope,
        ..two_way_settings()
    };
    let mut h = Harness::with_recording(Policy::default(), settings, Recording::All);
    h.devices.set_virtual_mic(VirtualMicStatus::Missing);
    h.devices.remove_device(&DeviceId::new(CABLE));
    h.devices.set_apps(vec![AppAudioInfo {
        id: AppId::new(CALL_APP),
        display_name: "Call".to_owned(),
        is_browser: false,
    }]);
    h.add_headphones();
    h.step(&[0.0; BLOCK_SAMPLES]);
    h
}

#[test]
fn switching_to_mine_stops_only_the_other_chain() {
    let mut h = Harness::two_way(Policy::default());
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, 3, 5);
    assert_eq!(h.outbound_sessions().len(), 1);
    assert_eq!(h.inbound_sessions().len(), 1);
    let mine = h.outbound_sessions()[0].clone();

    h.command(EngineCommand::SetCallScope(CallScope::Mine));
    talk(&mut h, 3, 6);

    assert_eq!(h.outbound_sessions().len(), 1, "the user's chain kept");
    assert!(!mine.is_closed(), "its session not renewed");
    assert_eq!(h.inbound_sessions().len(), 1, "no new call session");
    let stopped = h.inbound_sessions()[0].clone();
    assert!(stopped_sending(&mut h, &stopped), "the call chain stopped");
    assert_eq!(h.snapshot().settings.call_scope, CallScope::Mine);
}

#[test]
fn switching_back_to_both_starts_only_the_other_chain() {
    let mut h = Harness::two_way(Policy::default());
    h.command(EngineCommand::SetCallScope(CallScope::Mine));
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, 3, 5);
    assert_eq!(h.outbound_sessions().len(), 1);
    assert!(h.inbound_sessions().is_empty());
    let mine = h.outbound_sessions()[0].clone();

    h.command(EngineCommand::SetCallScope(CallScope::Both));
    talk(&mut h, 3, 6);

    assert_eq!(h.outbound_sessions().len(), 1, "the user's chain kept");
    assert!(!mine.is_closed(), "its session not renewed");
    assert_eq!(h.inbound_sessions().len(), 1, "the call chain started");
}

#[test]
fn switching_to_other_stops_only_the_user_chain() {
    let mut h = Harness::two_way(Policy::default());
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, 3, 5);
    let theirs = h.inbound_sessions()[0].clone();

    h.command(EngineCommand::SetCallScope(CallScope::Other));
    talk(&mut h, 3, 6);

    assert_eq!(h.inbound_sessions().len(), 1, "the call chain kept");
    assert!(!theirs.is_closed(), "its session not renewed");
    assert_eq!(
        h.outbound_sessions().len(),
        1,
        "no new session for the user"
    );
    let stopped = h.outbound_sessions()[0].clone();
    assert!(
        stopped_sending(&mut h, &stopped),
        "the user's chain stopped"
    );
}

#[test]
fn other_alone_needs_neither_microphone_nor_cable() {
    let mut h = without_cable(CallScope::Other);
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, 3, 5);

    assert_eq!(errors(&h, ErrorCode::VirtualMicMissing), 0);
    assert!(
        h.devices.capture(&DeviceId::new(MIC)).is_none(),
        "no microphone"
    );
    assert!(h.cable().is_none(), "no cable");
    assert!(h.outbound_sessions().is_empty());
    assert_eq!(h.inbound_sessions().len(), 1, "the call is translated");
}

#[test]
fn switching_to_mine_without_cable_reports_it_missing() {
    let mut h = without_cable(CallScope::Other);
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, 1, 5);
    assert_eq!(errors(&h, ErrorCode::VirtualMicMissing), 0);

    h.command(EngineCommand::SetCallScope(CallScope::Mine));
    talk(&mut h, 1, 6);
    assert_eq!(errors(&h, ErrorCode::VirtualMicMissing), 1);
}

#[test]
fn the_call_application_is_locked_while_translating() {
    let mut h = Harness::two_way(Policy::default());
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, 1, 5);
    h.events.clear();

    h.command(EngineCommand::SelectCallApp(None));
    assert_eq!(errors(&h, ErrorCode::LockedWhileLive), 1);
    assert_eq!(
        h.snapshot().settings.call_app,
        Some(AppId::new(CALL_APP)),
        "unchanged"
    );

    // Choosing the same application again is not a change.
    h.command(EngineCommand::SelectCallApp(Some(AppId::new(CALL_APP))));
    assert_eq!(errors(&h, ErrorCode::LockedWhileLive), 1);

    h.command(EngineCommand::SetTranslationEnabled(false));
    h.command(EngineCommand::SelectCallApp(None));
    assert_eq!(errors(&h, ErrorCode::LockedWhileLive), 1);
    assert_eq!(h.snapshot().settings.call_app, None, "accepted when off");
}
