//! J1-21: "try my voice" mode through the engine, on fake time. Each
//! sentence is translated, kept in memory and played in the headphones only
//! once the user clicks Stop; switching mode stops the previous one.

mod engine_support;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::try_voice::{TryVoiceOutcome, TryVoicePhase};
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::direction::Direction;
use anyvox_core::config::mode::Mode;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_testkit::signals;
use engine_support::try_voice::{echo, finish, run, run_until, secs, trying};
use engine_support::{CABLE, HEADPHONES, Harness, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

#[test]
fn nothing_plays_before_stop_then_the_whole_sentence_without_a_hole() {
    let mut h = trying();
    let cable_written = h.cable().map_or(0, |c| c.written_count());
    let saves = h.settings.saves();
    assert_eq!(h.snapshot().mode, Mode::TryVoice);
    assert!(h.events.contains(&EngineEvent::ModeChanged(Mode::TryVoice)));
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Listening);
    assert!(!h.snapshot().translation_enabled, "no call meanwhile");

    let mut echo = echo();
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::sine(RATE, 300.0, 0.3, secs(2.0));
    // A pause long enough to have ended a sentence, and nothing plays.
    let pause = signals::silence(RATE, secs(5.0));
    let signal = signals::concat(&[&quiet, &speech, &pause]);
    let phases = run(&mut h, &mut echo, &signal);
    assert!(phases.iter().all(|p| *p == TryVoicePhase::Listening));
    assert_eq!(h.service.opened(), 1, "a session translated the sentence");

    let playing = phases.len();
    let during = h.cable().expect("opened");
    finish(&mut h);
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Translating);
    assert!(run_until(&mut h, &mut echo, TryVoicePhase::Playing, 5));
    assert!(run_until(&mut h, &mut echo, TryVoicePhase::Idle, 400));
    assert_eq!(h.snapshot().mode, Mode::Call, "the try ends by itself");
    assert_eq!(h.snapshot().sentence.outcome, TryVoiceOutcome::Played);
    assert!(!h.snapshot().translation_enabled);
    assert!(h.service.last().expect("opened").is_closed());

    let headphones = h.headphones().expect("opened");
    let peaks = block_peaks(&h.heard());
    let first = peaks.iter().position(|p| *p > 0.01).expect("heard");
    assert!(
        first >= playing,
        "nothing before the end ({first} < {playing})"
    );
    let last = peaks.iter().rposition(|p| *p > 0.01).expect("heard");
    // The whole translation, played in one piece: about the 2 s of speech
    // (plus its pre-roll), never the original voice (0.3).
    assert!(
        peaks[first + 1..last]
            .iter()
            .all(|p| (*p - 0.5).abs() < 0.05),
        "no hole, translation only"
    );
    assert!(
        (190..=250).contains(&(last - first + 1)),
        "{} blocks",
        last - first + 1
    );
    assert!(headphones.gaps().is_empty(), "{:?}", headphones.gaps());

    assert_eq!(during.written_count(), cable_written, "cable left alone");
    let after = h.cable().expect("opened").written();
    assert!(
        after.iter().all(|s| s.abs() < 0.01),
        "nothing goes to the call once back in it"
    );
    assert_eq!(h.settings.saves(), saves, "nothing written");
    let changes: Vec<_> = h
        .events
        .iter()
        .filter_map(|e| match e {
            EngineEvent::TryVoiceChanged(s) => Some(s.phase),
            _ => None,
        })
        .collect();
    assert!(changes.ends_with(&[
        TryVoicePhase::Translating,
        TryVoicePhase::Playing,
        TryVoicePhase::Idle
    ]));
}

#[test]
fn a_recording_too_long_is_finished_and_played() {
    let mut h = trying();
    let mut echo = echo();
    // Speech-like: a steady tone would be learnt as background noise.
    let speech = signals::speech_like(RATE, secs(34.0), 7);
    let phases = run(&mut h, &mut echo, &speech);

    let playing = phases
        .iter()
        .position(|p| *p == TryVoicePhase::Playing)
        .expect("played");
    // Finished at 30 s of speech, while the user still speaks.
    assert!((2_990..=3_300).contains(&playing), "cut at {playing}");
    assert!(h.snapshot().sentence.too_long, "cut reported");
    // The 30 s kept then play to the end.
    assert!(run_until(&mut h, &mut echo, TryVoicePhase::Idle, 3_100));

    let peaks = block_peaks(&h.heard());
    let first = peaks.iter().position(|p| *p > 0.01).expect("heard");
    let last = peaks.iter().rposition(|p| *p > 0.01).expect("heard");
    assert!(first >= playing);
    assert!(last - first < 3_000, "at most 30 s kept");
    assert!(h.headphones().expect("opened").gaps().is_empty());
}

#[test]
fn switching_mode_stops_the_previous_one() {
    let mut h = Harness::new();
    h.add_headphones();
    h.step(&[0.0; BLOCK_SAMPLES]);

    // Call → try my voice: translation goes off, the output leaves the cable.
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert!(h.snapshot().translation_enabled);
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    assert!(!h.snapshot().translation_enabled);
    assert!(
        h.events
            .contains(&EngineEvent::TranslationEnabledChanged(false))
    );
    let cable = h.cable().expect("opened").written_count();
    let mut echo = echo();
    let speech = signals::sine(RATE, 300.0, 0.3, secs(1.0));
    let phases = run(&mut h, &mut echo, &speech);
    assert_eq!(phases.last(), Some(&TryVoicePhase::Listening));
    assert_eq!(h.cable().expect("opened").written_count(), cable);

    // Try my voice → call, mid-sentence: the sentence is dropped, nothing
    // more plays in the headphones, and the call mode starts switched off.
    let heard = h.headphones().expect("opened").written_count();
    h.command(EngineCommand::SetMode(Mode::Call));
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Idle);
    assert!(!h.snapshot().translation_enabled);
    let after = signals::silence(RATE, secs(4.0));
    run(&mut h, &mut echo, &after);
    assert_eq!(h.headphones().expect("opened").written_count(), heard);
    assert!(
        h.cable().expect("opened").written_count() > cable,
        "cable again"
    );

    // Switching translation on from "try my voice" goes back to the call.
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert!(h.snapshot().translation_enabled);
    let last = |wanted: &EngineEvent| h.events.iter().rposition(|e| e == wanted);
    let left = last(&EngineEvent::ModeChanged(Mode::Call)).expect("mode changed");
    let on = last(&EngineEvent::TranslationEnabledChanged(true)).expect("switched on");
    assert!(left < on, "the mode changes first");
}

#[test]
fn without_headphones_the_mode_reports_a_missing_device() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    assert!(h.events.contains(&EngineEvent::Error {
        direction: Some(Direction::Outbound),
        code: ErrorCode::DeviceNotFound,
    }));
    // The cable is never taken for headphones.
    let cable = h.cable().expect("opened").written_count();
    h.run(&signals::silence(RATE, secs(0.5)));
    assert_eq!(h.cable().expect("opened").written_count(), cable);
}

#[test]
fn the_cable_saved_as_headphones_is_not_played_on() {
    let mut h = Harness::new();
    h.add_headphones();
    h.command(EngineCommand::SelectHeadphones(Some(DeviceId::new(CABLE))));
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    let output = h.snapshot().devices.in_use.voice_output.as_ref();
    assert_eq!(output.map(|d| d.name.as_str()), Some(HEADPHONES));
}

#[test]
fn stop_without_speech_says_nothing_was_heard() {
    let mut h = trying();
    run(&mut h, &mut echo(), &signals::silence(RATE, secs(2.0)));
    finish(&mut h);
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert_eq!(h.snapshot().sentence.outcome, TryVoiceOutcome::NoSpeech);
    // Told until a mode is chosen, a new try included.
    run(&mut h, &mut echo(), &signals::silence(RATE, secs(1.0)));
    assert_eq!(h.snapshot().sentence.outcome, TryVoiceOutcome::NoSpeech);
    h.command(EngineCommand::SetMode(Mode::TryVoice));
    assert_eq!(h.snapshot().sentence.outcome, TryVoiceOutcome::None);
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Listening);
}

#[test]
fn stop_without_any_translation_says_so() {
    let mut h = trying();
    // Nothing is served: the service never answers.
    h.run(&signals::sine(RATE, 300.0, 0.3, secs(1.0)));
    finish(&mut h);
    h.run(&signals::silence(RATE, secs(9.0)));
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Translating);
    h.run(&signals::silence(RATE, secs(3.0)));
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert_eq!(
        h.snapshot().sentence.outcome,
        TryVoiceOutcome::NoTranslation
    );
}

#[test]
fn stop_while_still_speaking_keeps_what_was_said_and_nothing_after() {
    let mut h = trying();
    let mut echo = echo();
    let speech = signals::sine(RATE, 300.0, 0.3, secs(2.0));
    run(&mut h, &mut echo, &speech);
    finish(&mut h);
    // The microphone goes on hearing speech, to the end of the try.
    for block in signals::sine(RATE, 300.0, 0.3, secs(8.0)).chunks(BLOCK_SAMPLES) {
        if h.snapshot().mode != Mode::TryVoice {
            break;
        }
        echo.serve(&h);
        h.step(block);
    }
    assert_eq!(h.snapshot().mode, Mode::Call, "speech did not hold it");
    assert_eq!(h.snapshot().sentence.outcome, TryVoiceOutcome::Played);
    let heard = block_peaks(&h.heard())
        .iter()
        .filter(|p| **p > 0.01)
        .count();
    assert!((190..=250).contains(&heard), "2 s, no more: {heard}");
}

#[test]
fn stop_does_nothing_out_of_the_mode() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    finish(&mut h);
    assert!(h.snapshot().translation_enabled);
    assert_eq!(h.snapshot().mode, Mode::Call);
    assert_eq!(h.snapshot().sentence.outcome, TryVoiceOutcome::None);
}
