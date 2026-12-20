//! J1-21: edges of the "try my voice" mode through the engine, on fake
//! time: devices changing, leaving the mode during playback, late audio,
//! tries in a row and speech over the playback.

mod engine_support;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::try_voice::TryVoicePhase;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::direction::Direction;
use anyvox_core::config::mode::Mode;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::{DeviceFlow, DeviceId, DeviceKind};
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::ports::virtual_mic::VirtualMicStatus;
use anyvox_testkit::fake_devices::device;
use anyvox_testkit::signals;
use engine_support::try_voice::{echo, finish, run, run_until, secs, trying};
use engine_support::{CABLE, HEADPHONES, Harness, block_peaks, tone};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// One second of speech, Stop, then silence until the sentence plays.
fn speak_until_playing(h: &mut Harness, echo: &mut engine_support::Echo) {
    run(h, echo, &signals::sine(RATE, 300.0, 0.3, secs(1.0)));
    finish(h);
    assert!(
        run_until(h, echo, TryVoicePhase::Playing, 600),
        "the sentence plays"
    );
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()))
}

#[test]
fn headphones_unplugged_during_playback() {
    let mut h = trying();
    let mut echo = echo();
    speak_until_playing(&mut h, &mut echo);
    let during = h.cable().expect("opened");
    let written = during.written_count();

    h.devices.remove_device(&DeviceId::new(HEADPHONES));
    run(&mut h, &mut echo, &signals::silence(RATE, secs(3.0)));
    assert!(h.events.iter().any(|e| matches!(
        e,
        EngineEvent::Error {
            direction: Some(Direction::Outbound),
            code: ErrorCode::DeviceLost | ErrorCode::DeviceNotFound,
        }
    )));
    assert_eq!(h.snapshot().mode, Mode::Call, "the try ends anyway");
    assert_eq!(during.written_count(), written, "never the cable instead");
    assert!(
        peak(&h.cable().expect("opened").written()) < 0.01,
        "nor once back in the call"
    );
}

#[test]
fn selecting_headphones_moves_the_output() {
    let mut h = trying();
    h.devices.add_device(device(
        "headset",
        DeviceFlow::Render,
        DeviceKind::Physical,
        false,
    ));
    h.command(EngineCommand::SelectHeadphones(Some(DeviceId::new(
        "headset",
    ))));
    let headset = h
        .devices
        .render(&DeviceId::new("headset"))
        .expect("opened at once in this mode");
    // The harness plays only the default headphones: this one is played
    // here, a block per step.
    let mut echo = echo();
    let mut steps = 0;
    let speech = signals::sine(RATE, 300.0, 0.3, secs(1.0));
    let after = signals::silence(RATE, secs(5.0));
    for block in signals::concat(&[&speech, &after]).chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step(block);
        headset.play(BLOCK_SAMPLES);
        steps += 1;
        if steps == 100 {
            finish(&mut h);
        }
    }
    assert!(peak(&headset.played()) > 0.4, "the sentence plays there");
}

#[test]
fn leaving_during_playback_fades_out_and_closes_the_session() {
    let mut h = trying();
    let mut echo = echo();
    speak_until_playing(&mut h, &mut echo);
    run(&mut h, &mut echo, &signals::silence(RATE, secs(0.3)));
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Playing);
    let session = h.service.last().expect("opened");
    let headphones = h.headphones().expect("opened");

    h.command(EngineCommand::SetMode(Mode::Call));
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Idle);
    assert!(session.is_closed(), "not kept warm for the call");

    let written = headphones.written();
    let last = &written[written.len() - BLOCK_SAMPLES..];
    let before = &written[written.len() - 2 * BLOCK_SAMPLES..written.len() - BLOCK_SAMPLES];
    assert!(peak(before) > 0.4, "was playing");
    assert!(peak(&last[..48]) > 0.3, "the last block starts loud");
    assert!(peak(&last[BLOCK_SAMPLES - 48..]) < 0.05, "and fades out");
}

#[test]
fn late_translation_never_reaches_the_cable() {
    let mut h = trying();
    // A slow service: the sentence's translation is still due after the
    // switch.
    let mut echo = engine_support::Echo::new(secs(3.0), vec![0.5]);
    echo.answer_silence = false;
    let speech = signals::sine(RATE, 300.0, 0.3, secs(1.0));
    let after = signals::silence(RATE, secs(1.0));
    run(&mut h, &mut echo, &speech);
    finish(&mut h);
    run(&mut h, &mut echo, &after);
    let session = h.service.last().expect("opened");

    // Back to the call and translating.
    h.command(EngineCommand::SetMode(Mode::Call));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let played = h.played().len();
    let accepted = session.emit(SessionEvent::Audio(tone(0.5, secs(1.0))));
    assert!(!accepted, "the sentence's session is closed");
    run(&mut h, &mut echo, &signals::silence(RATE, secs(4.0)));
    assert!(echo.lost > 0, "its due answers were refused");
    assert!(
        peak(&h.played()[played..]) < 0.01,
        "nothing of the sentence in the call"
    );
}

#[test]
fn two_tries_in_a_row() {
    let mut h = trying();
    let mut echo = echo();
    for _ in 0..2 {
        h.command(EngineCommand::SetMode(Mode::TryVoice));
        speak_until_playing(&mut h, &mut echo);
        assert!(run_until(&mut h, &mut echo, TryVoicePhase::Idle, 300));
        // Each try opens the headphones anew.
        let heard = block_peaks(&h.heard())
            .iter()
            .filter(|p| **p > 0.01)
            .count();
        assert!((95..=150).contains(&heard), "its 1 s, once: {heard}");
    }
}

#[test]
fn speech_during_playback_is_neither_sent_nor_holds_the_try() {
    let mut h = trying();
    let mut echo = echo();
    speak_until_playing(&mut h, &mut echo);
    let playing_since = h.now();
    let opened = h.service.opened();

    // The user speaks over the playback, and on after it.
    run(
        &mut h,
        &mut echo,
        &signals::sine(RATE, 300.0, 0.3, secs(4.0)),
    );
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert_eq!(h.service.opened(), opened, "no session for it");
    let sessions = h.service.sessions();
    assert!(
        sessions
            .iter()
            .flat_map(|s| s.sent_log())
            .all(|c| c.at <= playing_since),
        "nothing sent from the playback on"
    );
}

#[test]
fn entering_during_speech_starts_the_sentence_at_once() {
    let mut h = Harness::new();
    h.add_headphones();
    let mut echo = echo();
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::sine(RATE, 300.0, 0.3, secs(0.5));
    run(&mut h, &mut echo, &signals::concat(&[&quiet, &speech]));
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    finish(&mut h);
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Translating);
}

#[test]
fn each_mode_reports_its_own_missing_output() {
    let mut h = Harness::new();
    h.devices.set_virtual_mic(VirtualMicStatus::Missing);
    h.devices.remove_device(&DeviceId::new(CABLE));
    run(&mut h, &mut echo(), &signals::silence(RATE, secs(6.0)));
    // The cable's own error is reported once.
    assert!(h.events.contains(&EngineEvent::Error {
        direction: Some(Direction::Outbound),
        code: ErrorCode::DeviceLost,
    }));
    h.events.clear();
    // No headphones either: the mode's own error is reported.
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    assert!(h.events.contains(&EngineEvent::Error {
        direction: Some(Direction::Outbound),
        code: ErrorCode::DeviceNotFound,
    }));
}
