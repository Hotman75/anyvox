//! J1-21: "try my voice" mode through the engine, on fake time. Each
//! sentence is translated, kept in memory and played in the headphones only
//! once it is over; switching mode stops the previous one.

mod engine_support;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::try_voice::TryVoicePhase;
use anyvox_core::audio::format::{BLOCK_SAMPLES, INTERNAL_SAMPLE_RATE};
use anyvox_core::config::direction::Direction;
use anyvox_core::config::mode::Mode;
use anyvox_core::error::ErrorCode;
use anyvox_core::ports::devices::DeviceId;
use anyvox_testkit::signals;
use engine_support::try_voice::{echo, run, secs, trying};
use engine_support::{CABLE, HEADPHONES, Harness, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

#[test]
fn nothing_plays_before_the_end_then_the_whole_sentence_without_a_hole() {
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
    let after = signals::silence(RATE, secs(8.0));
    let signal = signals::concat(&[&quiet, &speech, &after]);
    let phases = run(&mut h, &mut echo, &signal);

    assert_eq!(h.service.opened(), 1, "a session translated the sentence");
    let translating = phases
        .iter()
        .position(|p| *p == TryVoicePhase::Translating)
        .expect("sentence detected");
    let playing = phases
        .iter()
        .position(|p| *p == TryVoicePhase::Playing)
        .expect("sentence played");
    assert!(translating >= 100, "starts with speech");
    assert!(
        playing >= 300,
        "plays after the end of speech, at {playing}"
    );
    assert_eq!(phases.last(), Some(&TryVoicePhase::Listening));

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

    assert_eq!(
        h.cable().map_or(0, |c| c.written_count()),
        cable_written,
        "nothing goes to the call"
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
        TryVoicePhase::Listening
    ]));
}

#[test]
fn a_sentence_too_long_is_cut_and_played_with_a_fade() {
    let mut h = trying();
    let mut echo = echo();
    // Speech-like: a steady tone would be learnt as background noise.
    let speech = signals::speech_like(RATE, secs(34.0), 7);
    // The 30 s kept then play to the end.
    let after = signals::silence(RATE, secs(28.0));
    let signal = signals::concat(&[&speech, &after]);
    let phases = run(&mut h, &mut echo, &signal);

    let playing = phases
        .iter()
        .position(|p| *p == TryVoicePhase::Playing)
        .expect("played");
    // Cut at 30 s of speech, while the user still speaks.
    assert!((2_990..=3_060).contains(&playing), "cut at {playing}");
    assert!(h.snapshot().sentence.too_long, "cut reported");
    assert_eq!(h.snapshot().sentence.phase, TryVoicePhase::Listening);

    let peaks = block_peaks(&h.heard());
    let first = peaks.iter().position(|p| *p > 0.01).expect("heard");
    let last = peaks.iter().rposition(|p| *p > 0.01).expect("heard");
    assert!(first >= playing);
    assert!(last - first < 3_000, "at most 30 s kept");
    assert!(peaks[last] < 0.45, "ends with a fade, not a click");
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
    assert_eq!(phases.last(), Some(&TryVoicePhase::Translating));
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
