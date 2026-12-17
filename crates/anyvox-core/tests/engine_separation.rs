//! Two people speaking at once in the call, told apart: one session each,
//! both translations played together, and every way back to the whole sound.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::separation::{SeparationFallback, SeparationState};
use anyvox_core::ports::separator::SeparatorState;
use anyvox_core::ports::translation::SessionEvent;
use anyvox_core::session::close_reason::CloseReason;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::fake_session::OpenBehavior;
use anyvox_testkit::fake_sink::Recording;

use engine_support::separated::{silence, speech};
use engine_support::{Echo, Harness, block_peaks};

/// Answers of the first voice's session at 0.2, of the next ones at 0.3.
fn echo() -> Echo {
    let mut echo = Echo::new(Duration::from_millis(300), vec![0.2, 0.3]);
    echo.answer_silence = false;
    echo
}

/// Translation on, the option on, and a moment of silence.
fn started() -> (Harness, Echo) {
    let mut h = Harness::separated();
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    (h, echo)
}

/// Loudest block played since `from`.
fn loudest(h: &Harness, from: usize) -> f32 {
    block_peaks(&h.heard()[from..])
        .into_iter()
        .fold(0.0, f32::max)
}

/// Whether a session received anything but silence.
fn received_speech(samples: &[i16]) -> bool {
    samples.iter().any(|s| s.unsigned_abs() > 300)
}

#[test]
fn off_by_default_nothing_is_opened() {
    let mut h = Harness::two_way(Policy::default());
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_voices(&mut echo, &speech(3, 1), &speech(3, 2));
    assert_eq!(h.separation.opened(), 0);
    assert_eq!(h.inbound_sessions().len(), 1);
    assert_eq!(h.separation_state(), SeparationState::Off);
    assert!(h.snapshot().separation.available);
}

#[test]
fn one_person_alone_costs_one_session() {
    let (mut h, mut echo) = started();
    assert_eq!(h.separation_state(), SeparationState::On);
    h.run_voices(&mut echo, &speech(4, 1), &silence(4));
    assert_eq!(h.first_sessions().len(), 1);
    assert_eq!(h.second_sessions().len(), 0);
    assert!(loudest(&h, 0) > 0.1, "translated all the same");
}

#[test]
fn two_people_get_a_session_each_and_are_heard_together() {
    let (mut h, mut echo) = started();
    h.run_voices(&mut echo, &speech(5, 1), &speech(5, 2));
    let (first, second) = (h.first_sessions(), h.second_sessions());
    assert_eq!((first.len(), second.len()), (1, 1));
    assert!(received_speech(&first[0].sent_samples()));
    assert!(received_speech(&second[0].sent_samples()));
    assert_ne!(first[0].sent_samples(), second[0].sent_samples());
    let peak = loudest(&h, 0);
    assert!(peak > 0.35, "0.2 and 0.3 at once: {peak}");
}

#[test]
fn both_voices_count_in_the_usage() {
    let alone = {
        let (mut h, mut echo) = started();
        h.run_voices(&mut echo, &speech(5, 1), &silence(5));
        h.snapshot().usage
    };
    let (mut h, mut echo) = started();
    h.run_voices(&mut echo, &speech(5, 1), &speech(5, 2));
    let both = h.snapshot().usage;
    assert_ne!(alone, both);
}

#[test]
fn the_separator_getting_ready_lets_the_whole_sound_through() {
    let mut h = Harness::separated();
    let mut echo = echo();
    h.separation.set_state(SeparatorState::Preparing);
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert_eq!(h.separation_state(), SeparationState::Preparing);
    h.run_voices(&mut echo, &speech(3, 1), &speech(3, 2));
    assert!(received_speech(&h.first_sessions()[0].sent_samples()));
    assert!(h.second_sessions().is_empty());
    h.separation.set_state(SeparatorState::Running);
    h.run_voices(&mut echo, &silence(1), &silence(1));
    assert_eq!(h.separation_state(), SeparationState::On);
    assert_eq!(h.separation.opened(), 1);
}

#[test]
fn unavailable_it_is_said_and_everything_is_translated_whole() {
    let mut h = Harness::separated();
    let mut echo = echo();
    h.separation.set_available(false);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_voices(&mut echo, &speech(3, 1), &speech(3, 2));
    assert_eq!(
        h.separation_state(),
        SeparationState::FellBack(SeparationFallback::Unavailable)
    );
    assert!(!h.snapshot().separation.available);
    assert_eq!(h.inbound_sessions().len(), 1);
}

#[test]
fn asked_for_again_once_available_it_starts_during_the_call() {
    let mut h = Harness::separated();
    let mut echo = echo();
    h.separation.set_available(false);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    h.separation.set_available(true);
    h.command(EngineCommand::SetSeparateVoices(true));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    assert_eq!(h.separation_state(), SeparationState::On);
}

#[test]
fn too_slow_it_gives_up_without_losing_the_first_voice() {
    let (mut h, mut echo) = started();
    h.separation.set_lag(40);
    h.run_voices(&mut echo, &speech(5, 1), &speech(5, 2));
    let fallback = SeparationState::FellBack(SeparationFallback::TooSlow);
    assert_eq!(h.separation_state(), fallback);
    let told = h
        .events
        .iter()
        .filter(|e| matches!(e, EngineEvent::SeparationChanged(s) if s.state == fallback))
        .count();
    assert_eq!(told, 1, "told once");
    h.run_voices(&mut echo, &silence(12), &silence(12));
    assert!(!h.separation.is_open());
    let from = h.heard().len();
    h.run_voices(&mut echo, &speech(3, 3), &silence(3));
    assert!(loudest(&h, from) > 0.1, "still translating");

    // Switched off then on, it is tried again.
    h.separation.set_lag(2);
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert_eq!(h.separation_state(), SeparationState::Off);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    assert_eq!(h.separation_state(), SeparationState::On);
}

#[test]
fn a_separator_that_stops_is_told() {
    let (mut h, mut echo) = started();
    h.separation.set_state(SeparatorState::Failed);
    h.run_voices(&mut echo, &silence(1), &silence(1));
    assert_eq!(
        h.separation_state(),
        SeparationState::FellBack(SeparationFallback::Unavailable)
    );
}

#[test]
fn a_second_session_refused_leaves_the_first_one_at_work() {
    for reason in [CloseReason::Quota, CloseReason::ServiceUnavailable] {
        let (mut h, mut echo) = started();
        h.run_voices(&mut echo, &speech(3, 1), &silence(3));
        assert_eq!(h.first_sessions().len(), 1);
        h.service.set_open_behavior(OpenBehavior::Fail(reason));
        h.run_voices(&mut echo, &speech(12, 1), &speech(12, 2));
        assert_eq!(
            h.separation_state(),
            SeparationState::FellBack(SeparationFallback::SecondSessionRefused),
            "{reason:?}"
        );
        assert_eq!(h.snapshot().inbound.last_error, None, "{reason:?}");
        assert!(!h.first_sessions()[0].is_closed(), "{reason:?}");
        let from = h.heard().len();
        h.run_voices(&mut echo, &speech(3, 3), &silence(3));
        assert!(loudest(&h, from) > 0.1, "{reason:?}: still translating");
    }
}

#[test]
fn a_quota_reached_by_both_is_tried_again_once_then_both_come_back() {
    let (mut h, mut echo) = started();
    h.run_voices(&mut echo, &speech(4, 1), &speech(4, 2));
    assert_eq!(h.second_sessions().len(), 1);
    // Attempts stay pending: the test answers them.
    h.service.set_open_behavior(OpenBehavior::Pending);
    let refused = SessionEvent::Closed(CloseReason::Quota);
    assert!(h.first_sessions()[0].emit(refused.clone()));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    let opened = h.service.opened();
    while h.service.opened() == opened {
        h.run_voices(&mut echo, &speech(1, 3), &speech(1, 4));
        assert!(h.heard().len() < 48_000 * 90, "never tried again");
    }
    h.run_voices(&mut echo, &speech(2, 5), &speech(2, 6));
    assert_eq!(h.service.opened(), opened + 1, "one attempt for both");
    let attempt = h.first_sessions().pop().expect("the first voice's");
    assert!(attempt.emit(refused));
    h.run_voices(&mut echo, &speech(2, 7), &speech(2, 8));
    assert_eq!(h.separation_state(), SeparationState::On, "not given up");

    h.service.set_open_behavior(OpenBehavior::Ready);
    h.run_voices(&mut echo, &speech(70, 9), &speech(70, 10));
    assert_eq!(h.separation_state(), SeparationState::On);
    assert!(!h.second_sessions().pop().expect("second").is_closed());
}

#[test]
fn a_deleted_key_closes_the_warm_sessions_of_both_voices() {
    let (mut h, mut echo) = started();
    h.run_voices(&mut echo, &speech(4, 1), &speech(4, 2));
    h.command(EngineCommand::SetTranslationEnabled(false));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    assert!(h.service.open_now() >= 2, "both warm");
    let key = h.snapshot().api_keys.active;
    h.command(EngineCommand::ClearApiKey(key));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    assert_eq!(h.service.open_now(), 0);
}

#[test]
fn switched_off_during_the_call_everything_heard_is_still_sent() {
    let (mut h, mut echo) = started();
    h.run_voices(&mut echo, &speech(3, 1), &speech(3, 2));
    h.command(EngineCommand::SetSeparateVoices(false));
    assert_eq!(h.separation_state(), SeparationState::Off);
    h.run_voices(&mut echo, &silence(12), &silence(12));
    assert!(!h.separation.is_open());
    let sent = h.first_sessions()[0].sent_samples().len();
    h.run_voices(&mut echo, &speech(3, 4), &silence(3));
    let sessions = h.first_sessions();
    let after: usize = sessions.iter().map(|s| s.sent_samples().len()).sum();
    assert!(after > sent, "the whole sound goes on");
    h.command(EngineCommand::SetSeparateVoices(true));
    h.run_voices(&mut echo, &silence(1), &silence(1));
    assert_eq!(h.separation_state(), SeparationState::On);
}

#[test]
fn translation_switched_off_closes_both_sessions() {
    let policy = Policy {
        warm_close: Duration::from_secs(3),
        ..Policy::default()
    };
    let mut h = Harness::separated_with(policy, Recording::All);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.run_voices(&mut echo, &speech(4, 1), &speech(4, 2));
    assert_eq!(h.second_sessions().len(), 1);
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert!(!h.separation.is_open());
    h.run_voices(&mut echo, &silence(5), &silence(5));
    assert_eq!(h.service.open_now(), 0);
}

#[test]
fn never_more_than_four_sessions_while_they_are_renewed() {
    let policy = Policy {
        renew_at_age: Duration::from_secs(30),
        assumed_lifetime: Duration::from_secs(60),
        switch_margin: Duration::from_secs(10),
        ..Policy::default()
    };
    let mut h = Harness::separated_with(policy, Recording::CountersOnly);
    let mut echo = echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut most = 0;
    for turn in 0..18 {
        // Pieces of one second, to watch the sessions closely.
        let voices = [0, 100, 200].map(|seed| speech(8, seed + turn));
        for second in 0..8 {
            let piece = |voice: &[f32]| {
                let len = voice.len() / 8;
                voice[second * len..(second + 1) * len].to_vec()
            };
            let [mine, first, other] = voices.each_ref().map(|voice| piece(voice));
            h.run_call(&mut echo, &mine, &first, &other);
            most = most.max(h.service.open_now());
        }
        h.run_voices(&mut echo, &silence(2), &silence(2));
        most = most.max(h.service.open_now());
    }
    assert!((3..=4).contains(&most), "{most}");
    assert!(h.outbound_sessions().len() > 2, "renewed");
    assert!(h.first_sessions().len() > 2, "renewed");
    assert!(h.second_sessions().len() > 2, "renewed");
    assert_eq!(h.separation_state(), SeparationState::On);
}
