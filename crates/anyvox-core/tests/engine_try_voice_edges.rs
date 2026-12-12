//! J1-21: edges of the "try my voice" mode through the engine, on fake
//! time: devices changing, leaving the mode during playback, late audio,
//! sentences in a row and speech over the playback.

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
use engine_support::try_voice::{echo, run, run_until, secs, trying};
use engine_support::{CABLE, HEADPHONES, Harness, block_peaks, tone};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

/// One second of speech, then silence until the sentence plays.
fn speak_until_playing(h: &mut Harness, echo: &mut engine_support::Echo) {
    run(h, echo, &signals::sine(RATE, 300.0, 0.3, secs(1.0)));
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
    let cable = h.cable().expect("opened").written_count();

    h.devices.remove_device(&DeviceId::new(HEADPHONES));
    run(&mut h, &mut echo, &signals::silence(RATE, secs(3.0)));
    assert!(h.events.iter().any(|e| matches!(
        e,
        EngineEvent::Error {
            direction: Some(Direction::Outbound),
            code: ErrorCode::DeviceLost | ErrorCode::DeviceNotFound,
        }
    )));
    assert_eq!(h.snapshot().mode, Mode::TryVoice);
    assert_eq!(
        h.snapshot().try_voice.phase,
        TryVoicePhase::Listening,
        "the sentence ends anyway"
    );
    assert_eq!(
        h.cable().expect("opened").written_count(),
        cable,
        "never the cable instead"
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
    let speech = signals::sine(RATE, 300.0, 0.3, secs(1.0));
    let after = signals::silence(RATE, secs(5.0));
    for block in signals::concat(&[&speech, &after]).chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step(block);
        headset.play(BLOCK_SAMPLES);
    }
    assert!(peak(&headset.played()) > 0.4, "the sentence plays there");
}

#[test]
fn leaving_during_playback_fades_out_and_closes_the_session() {
    let mut h = trying();
    let mut echo = echo();
    speak_until_playing(&mut h, &mut echo);
    run(&mut h, &mut echo, &signals::silence(RATE, secs(0.3)));
    assert_eq!(h.snapshot().try_voice.phase, TryVoicePhase::Playing);
    let session = h.service.last().expect("opened");
    let headphones = h.headphones().expect("opened");

    h.command(EngineCommand::SetMode(Mode::Call));
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert_eq!(h.snapshot().try_voice.phase, TryVoicePhase::Idle);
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
    run(&mut h, &mut echo, &signals::concat(&[&speech, &after]));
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
fn two_sentences_in_a_row() {
    let mut h = trying();
    let mut echo = echo();
    let speech = signals::sine(RATE, 300.0, 0.3, secs(1.0));
    let pause = signals::silence(RATE, secs(5.0));
    let signal = signals::concat(&[&speech, &pause, &speech, &pause]);
    let phases = run(&mut h, &mut echo, &signal);

    let starts = phases
        .windows(2)
        .filter(|w| w[0] != TryVoicePhase::Playing && w[1] == TryVoicePhase::Playing)
        .count();
    assert_eq!(starts, 2, "each sentence plays");
    let peaks = block_peaks(&h.heard());
    let bursts = peaks
        .windows(2)
        .filter(|w| w[0] < 0.01 && w[1] > 0.01)
        .count();
    assert_eq!(bursts, 2, "two separate sentences heard");
    assert_eq!(phases.last(), Some(&TryVoicePhase::Listening));
}

#[test]
fn speech_during_playback_is_not_sent_then_starts_a_sentence() {
    let mut h = trying();
    let mut echo = echo();
    speak_until_playing(&mut h, &mut echo);
    let playing_since = h.now();
    let session = h.service.last().expect("opened");

    // The user speaks over the playback, and on after it.
    let speech = signals::sine(RATE, 300.0, 0.3, secs(4.0));
    let mut playing_until = None;
    for block in speech.chunks(BLOCK_SAMPLES) {
        echo.serve(&h);
        h.step(block);
        if playing_until.is_none() && h.snapshot().try_voice.phase != TryVoicePhase::Playing {
            playing_until = Some(h.now());
        }
    }
    let playing_until = playing_until.expect("the playback ends");
    assert_eq!(
        h.snapshot().try_voice.phase,
        TryVoicePhase::Translating,
        "speech going on starts the next sentence"
    );
    let sessions = h.service.sessions();
    let sent: Vec<_> = sessions.iter().flat_map(|s| s.sent_log()).collect();
    assert!(
        sent.iter()
            .all(|c| c.at <= playing_since || c.at >= playing_until),
        "nothing sent during the playback"
    );
    assert!(
        sent.iter().any(|c| c.at >= playing_until),
        "sent again afterwards"
    );
    assert!(!session.is_closed() || h.service.opened() > 1);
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
    assert_eq!(h.snapshot().try_voice.phase, TryVoicePhase::Translating);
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
