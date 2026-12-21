//! J3-1: the pause (an aside during a call) stops sending and playing new
//! translation without closing the session, keeps the original voice off
//! the cable, gives the listened application its own level back, and
//! resumes on the same session.

mod engine_support;

use std::time::Duration;

use anyvox_core::api::command::EngineCommand;
use anyvox_core::api::event::EngineEvent;
use anyvox_core::api::snapshot::OutputRoute;
use anyvox_core::audio::format::INTERNAL_SAMPLE_RATE;
use anyvox_core::error::ErrorCode;
use anyvox_core::session::policy::Policy;
use anyvox_testkit::signals;
use engine_support::listen::echo as listen_echo;
use engine_support::listen::{ORIGINAL_LEVEL, assert_restored, lowered_now, play};
use engine_support::{Echo, Harness, block_peaks};

const RATE: u32 = INTERNAL_SAMPLE_RATE;

fn secs(s: f32) -> Duration {
    Duration::from_secs_f32(s)
}

/// Translation on, a phrase translated, its stream over: the session idle.
fn after_a_phrase() -> (Harness, Echo) {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    echo.answer_silence = false;
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(2.0), 3);
    let after = signals::silence(RATE, secs(6.0));
    let signal = signals::concat(&[&quiet, &speech, &after]);
    h.run_with(&signal, |h| echo.serve(h));
    assert_eq!(h.service.opened(), 1);
    (h, echo)
}

#[test]
fn the_aside_is_neither_sent_nor_heard_and_the_session_stays_open() {
    let (mut h, mut echo) = after_a_phrase();
    let sent = h.service.last().expect("opened").sent_samples().len();
    h.events.clear();
    h.command(EngineCommand::ToggleTranslationPaused);
    assert!(h.snapshot().translation_paused);
    assert!(h.snapshot().translation_enabled);
    assert!(
        h.events
            .contains(&EngineEvent::TranslationPausedChanged(true))
    );
    assert_ne!(h.snapshot().outbound.output, OutputRoute::Original);

    let before = h.played().len();
    let aside = signals::speech_like(RATE, secs(3.0), 7);
    let after = signals::silence(RATE, secs(1.0));
    h.run_with(&signals::concat(&[&aside, &after]), |h| echo.serve(h));
    let session = h.service.last().expect("opened");
    assert_eq!(session.sent_samples().len(), sent, "nothing sent");
    assert!(!session.is_closed(), "the session stays open");
    assert!(
        block_peaks(&h.played()[before..]).iter().all(|p| *p < 1e-3),
        "the interlocutor hears nothing"
    );

    h.command(EngineCommand::SetTranslationPaused(false));
    assert!(!h.snapshot().translation_paused);
    let speech = signals::speech_like(RATE, secs(2.0), 9);
    h.run_with(&speech, |h| echo.serve(h));
    assert_eq!(h.service.opened(), 1, "resumed on the same session");
    assert!(
        h.service.last().expect("opened").sent_samples().len() > sent,
        "the next speech is sent"
    );
}

/// Paused mid-phrase: the translation already queued finishes, nothing
/// new is played after it, and the session stays open.
#[test]
fn a_pause_mid_phrase_lets_the_queued_translation_finish_then_silence() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationEnabled(true));
    let mut echo = Echo::new(Duration::from_millis(400), vec![0.5]);
    let quiet = signals::silence(RATE, secs(1.0));
    let speech = signals::speech_like(RATE, secs(2.0), 3);
    h.run_with(&signals::concat(&[&quiet, &speech]), |h| echo.serve(h));
    h.command(EngineCommand::SetTranslationPaused(true));
    let before = h.played().len();
    let rest = signals::speech_like(RATE, secs(3.0), 4);
    h.run_with(&rest, |h| echo.serve(h));
    let peaks = block_peaks(&h.played()[before..]);
    let last_sound = peaks.iter().rposition(|p| *p >= 1e-3).unwrap_or(0);
    assert!(last_sound < 150, "still playing after {last_sound} blocks");
    assert!(
        !h.service.last().expect("opened").is_closed(),
        "the session stays open"
    );
}

#[test]
fn a_pause_is_ignored_while_translation_is_off() {
    let mut h = Harness::new();
    h.command(EngineCommand::SetTranslationPaused(true));
    assert!(!h.snapshot().translation_paused);
    h.command(EngineCommand::ToggleTranslationPaused);
    assert!(!h.snapshot().translation_paused);
    assert!(
        !h.events
            .iter()
            .any(|e| matches!(e, EngineEvent::TranslationPausedChanged(_)))
    );
}

#[test]
fn switching_off_ends_the_pause() {
    let (mut h, _) = after_a_phrase();
    h.command(EngineCommand::SetTranslationPaused(true));
    h.events.clear();
    h.command(EngineCommand::SetTranslationEnabled(false));
    assert!(!h.snapshot().translation_paused);
    assert!(
        h.events
            .contains(&EngineEvent::TranslationPausedChanged(false))
    );
    h.command(EngineCommand::SetTranslationEnabled(true));
    assert!(!h.snapshot().translation_paused, "switched on, it runs");
}

#[test]
fn the_listened_application_is_back_to_its_level_while_paused() {
    let (mut h, mut echo) = lowered_now();
    h.command(EngineCommand::SetTranslationPaused(true));
    assert_restored(&h);
    // The application goes on talking: never lowered during the pause.
    let talk = signals::speech_like(RATE, secs(3.0), 12);
    play(&mut h, &mut echo, &talk);
    assert_eq!(h.player_level(), Some(ORIGINAL_LEVEL));
    play(&mut h, &mut echo, &signals::silence(RATE, secs(5.0)));

    // Resumed: lowered again by the usual rule, once its translation plays.
    h.command(EngineCommand::SetTranslationPaused(false));
    let mut lowest = ORIGINAL_LEVEL;
    let talk = signals::speech_like(RATE, secs(3.0), 13);
    for block in talk.chunks(anyvox_core::audio::format::BLOCK_SAMPLES) {
        play(&mut h, &mut echo, block);
        lowest = lowest.min(h.player_level().unwrap_or(ORIGINAL_LEVEL));
    }
    assert!(lowest < ORIGINAL_LEVEL - 0.1, "lowered again: {lowest}");
}

/// Listening (continuous sending), paused long enough for the session to
/// close: stopping then must open nothing on the way out.
#[test]
fn stopping_a_long_pause_opens_nothing() {
    let policy = Policy {
        idle_close: Duration::from_secs(2),
        ..Policy::default()
    };
    let mut h = Harness::listen(policy);
    let mut echo = listen_echo();
    h.command(EngineCommand::SetTranslationEnabled(true));
    play(
        &mut h,
        &mut echo,
        &signals::speech_like(RATE, secs(3.0), 21),
    );
    h.command(EngineCommand::SetTranslationPaused(true));
    play(&mut h, &mut echo, &signals::silence(RATE, secs(6.0)));
    let opened = h.service.opened();
    assert!(h.service.last().expect("opened").is_closed(), "closed idle");

    h.command(EngineCommand::SetTranslationEnabled(false));
    play(&mut h, &mut echo, &signals::silence(RATE, secs(1.0)));
    assert_eq!(h.service.opened(), opened, "nothing opened by the stop");
    assert!(!h.snapshot().translation_paused);
}

/// The pause is the user's choice: its quiet does not count towards the
/// automatic stop, which waits again from the resume.
#[test]
fn the_automatic_stop_waits_through_the_pause() {
    let policy = Policy {
        idle_stop: Duration::from_secs(5),
        ..Policy::default()
    };
    let mut h = Harness::with_policy(policy);
    h.command(EngineCommand::SetTranslationEnabled(true));
    h.command(EngineCommand::SetTranslationPaused(true));
    h.run(&signals::silence(RATE, secs(8.0)));
    assert!(h.snapshot().translation_enabled, "still on while paused");

    h.command(EngineCommand::SetTranslationPaused(false));
    h.run(&signals::silence(RATE, secs(4.0)));
    assert!(h.snapshot().translation_enabled, "counted from the resume");
    h.run(&signals::silence(RATE, secs(2.0)));
    assert!(!h.snapshot().translation_enabled);
    assert!(h.events.iter().any(|e| matches!(
        e,
        EngineEvent::Error {
            code: ErrorCode::IdleStopped,
            ..
        }
    )));
}
