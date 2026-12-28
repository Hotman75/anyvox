//! Translation forgotten on stops by itself once nothing is heard, says
//! why, keeps the recording and puts the listened application back.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::recording::RecordingState;
use anyvox_core::config::direction::Direction;
use anyvox_core::config::received_as::ReceivedAs;
use anyvox_core::error::ErrorCode;
use anyvox_core::pipeline::recording::MAX_RECORDING;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::policy::Policy;
use anyvox_core::text::fragment::{TextFragment, TextKind};
use anyvox_testkit::signals;
use engine_support::speak::{quiet, recording, talk, voice};
use engine_support::{Harness, listen, speak};

/// Short automatic stop, so the tests stay quick.
fn policy() -> Policy {
    Policy {
        idle_stop: Duration::from_secs(8),
        ..Policy::default()
    }
}

fn idle_stops(h: &Harness) -> usize {
    h.events
        .iter()
        .filter(|e| {
            matches!(
                e,
                EngineEvent::Error {
                    code: ErrorCode::IdleStopped,
                    ..
                }
            )
        })
        .count()
}

#[test]
fn silence_switches_translation_off_once_and_says_why() {
    let mut h = Harness::with_policy(policy());
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&quiet(7.5));
    assert!(h.snapshot().translation_enabled, "not yet");
    h.run(&quiet(1.0));
    assert!(!h.snapshot().translation_enabled);
    h.run(&quiet(10.0));
    assert_eq!(idle_stops(&h), 1);
    let position = |wanted: fn(&EngineEvent) -> bool| h.events.iter().position(wanted);
    let reason = position(|e| {
        matches!(
            e,
            EngineEvent::Error {
                code: ErrorCode::IdleStopped,
                ..
            }
        )
    });
    let off = position(|e| matches!(e, EngineEvent::TranslationEnabledChanged(false)));
    assert!(reason.is_some() && reason < off, "the reason comes first");
}

#[test]
fn off_nothing_is_counted_and_a_new_start_counts_afresh() {
    let mut h = Harness::with_policy(policy());
    h.run(&quiet(10.0));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&quiet(5.0));
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run(&quiet(1.0));
    assert!(h.snapshot().translation_enabled);
    assert_eq!(idle_stops(&h), 0);
}

#[test]
fn listened_speech_puts_the_stop_off_then_the_application_is_set_back() {
    let mut h = Harness::listen(policy());
    let mut echo = listen::echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    for seed in [3, 4, 5] {
        listen::play(&mut h, &mut echo, &listen::speech_then_silence(seed));
    }
    assert!(h.snapshot().translation_enabled, "18 s with speech");
    let silence = signals::silence(listen::RATE, Duration::from_secs(10));
    listen::play(&mut h, &mut echo, &silence);
    assert!(!h.snapshot().translation_enabled);
    assert_eq!(idle_stops(&h), 1);
    listen::assert_restored(&h);
    assert!(
        h.events.iter().any(|e| matches!(
            e,
            EngineEvent::PlaybackSummary {
                direction: Direction::Inbound,
                ..
            }
        )),
        "playback summed up"
    );
}

#[test]
fn the_recording_is_kept() {
    let mut h = recording(MAX_RECORDING);
    let mut echo = speak::echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    talk(&mut h, &mut echo, &voice(2.0));
    let wait = Policy::default().idle_stop + Duration::from_secs(5);
    talk(&mut h, &mut echo, &quiet(wait.as_secs_f32()));
    assert!(!h.snapshot().translation_enabled);
    assert_eq!(h.snapshot().recording.state, RecordingState::Ready);
}

#[test]
fn a_translation_heard_without_detected_speech_puts_the_stop_off() {
    let mut h = Harness::listen(policy());
    let mut echo = listen::echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(listen::RATE, Duration::from_secs(3), 11);
    listen::play(&mut h, &mut echo, &speech);
    // No more speech detected, but the service keeps translating.
    echo.answer_silence = true;
    let silence = signals::silence(listen::RATE, Duration::from_secs(12));
    listen::play(&mut h, &mut echo, &silence);
    assert!(h.snapshot().translation_enabled, "12 s of translation");
    echo.answer_silence = false;
    listen::play(&mut h, &mut echo, &silence);
    assert!(!h.snapshot().translation_enabled);
}

#[test]
fn words_received_put_the_stop_off() {
    let mut h = Harness::listen(policy());
    let mut echo = listen::echo();
    h.command(EngineCommand::SetTextPanelOpen(true));
    h.command(EngineCommand::SetTextVisible(true));
    h.command(EngineCommand::SetReceivedAs(ReceivedAs::Text));
    h.command(EngineCommand::SetTranslationEnabled(true));
    let speech = signals::speech_like(listen::RATE, Duration::from_secs(3), 11);
    listen::play(&mut h, &mut echo, &speech);
    let pause = signals::silence(listen::RATE, Duration::from_secs(5));
    for _ in 0..3 {
        listen::play(&mut h, &mut echo, &pause);
        let words = TextFragment::new(TextKind::Translated, "Bonjour");
        assert!(h.service.sessions()[0].emit(SessionEvent::Text(words)));
    }
    assert!(h.snapshot().translation_enabled, "15 s of words");
    listen::play(&mut h, &mut echo, &pause);
    listen::play(&mut h, &mut echo, &pause);
    assert!(!h.snapshot().translation_enabled);
}
